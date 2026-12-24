//! Kübajın bağımsız denetimi: elle hesap, kapalı formül ve en kesit kullanmayan plan ızgarası.

use pegax_calc::alignment::Pi;
use pegax_calc::earthwork::{cross_section, stations, table, End};
use pegax_calc::profile::Pvi;
use pegax_calc::road::{Design, Road};
use pegax_calc::station::Equation;
use pegax_tin::{analysis, Builder, Tin};

/// `f(x, y)` kotlu, `step` aralıklı üçgen ızgara.
fn terrain(size: [f64; 2], step: f64, f: impl Fn(f64, f64) -> f64) -> Tin {
    let mut b = Builder::default();
    let p = |i: usize, j: usize| {
        let (x, y) = (i as f64 * step - 100.0, j as f64 * step - size[1] / 2.0);
        [x, y, f(x, y)]
    };
    for i in 0..(size[0] / step) as usize {
        for j in 0..(size[1] / step) as usize {
            b.add([p(i, j), p(i + 1, j), p(i + 1, j + 1)], 0).unwrap();
            b.add([p(i, j), p(i + 1, j + 1), p(i, j + 1)], 0).unwrap();
        }
    }
    Tin::new(b.build().unwrap())
}

fn road(pis: &[[f64; 2]], z: &[(f64, f64)]) -> Road {
    Road {
        pis: pis.iter().map(|p| Pi { x: p[0], y: p[1], ..Default::default() }).collect(),
        pvis: z.iter().map(|p| Pvi { s: p.0, z: p.1, l: None }).collect(),
        lanes: Some(4.0),
        shoulder: Some(1.0),
        crossfall: Some(0.0),
        ditch_depth: Some(0.0),
        widening: false,
        superelevation: false,
        ..Default::default()
    }
}
fn design(r: &Road, t: &Tin) -> Design {
    Design::new(r, |a| analysis::ground_line(t, a.pis[0], a.pis[1])).unwrap()
}

/// Düz zeminde yarma: taban 10 m, derinlik 4 m, şev 1:1 → (10 + 4)·4 = 56 m². Dolgu 1:1,5, 2 m → (10 + 3)·2 = 26 m².
#[test]
fn trapezoids_on_level_ground() {
    let t = terrain([400.0, 200.0], 10.0, |_, _| 50.0);
    let r = road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, 46.0), (200.0, 46.0)]);
    let k = table(&design(&r, &t), &t);
    assert!((k.cut - 56.0 * 200.0).abs() < 1e-6 && k.fill == 0.0, "{k:?}");
    assert_eq!((k.rows.len(), k.open, k.missing), (11, 0, 0));
    assert!((k.rows[3].toes[0] + 9.0).abs() < 1e-9 && (k.rows[3].toes[1] - 9.0).abs() < 1e-9);

    let r = Road { compaction: Some(1.2), ..road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, 52.0), (200.0, 52.0)]) };
    let k = table(&design(&r, &t), &t);
    assert!((k.fill - 26.0 * 200.0).abs() < 1e-6 && k.cut == 0.0);
    assert!((k.rows.last().unwrap().mass + 1.2 * 26.0 * 200.0).abs() < 1e-6);

    // hendek (0,5 m derin, 0,5 m taban, 1:1,5) ve 0,6 m üstyapı: yan başına hendek alanı + platformda kazı
    let r = Road { ditch_depth: Some(0.5), pavement: Some(0.6), ..road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, 46.0), (200.0, 46.0)]) };
    let c = cross_section(&design(&r, &t), &t, 50.0);
    let side = 0.75 * (4.0 + 4.5) / 2.0 + 0.5 * 4.5 + 4.5 * 4.5 / 2.0;
    assert!((c.area.cut - (10.0 * 4.6 + 2.0 * side)).abs() < 1e-9, "{:?}", c.area);
    assert_eq!(c.ends, [End::Cut, End::Cut]);
}

/// Yan eğimli zemin (%20): şev uçları kapalı formülle. Sağda zemin yükselir.
#[test]
fn toes_on_a_side_slope() {
    let t = terrain([400.0, 200.0], 10.0, |_, y| 50.0 - 0.2 * y);
    let r = road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, 50.0), (200.0, 50.0)]);
    let c = cross_section(&design(&r, &t), &t, 100.0);
    assert_eq!(c.ends, [End::Fill, End::Cut]);
    // sağ: 50 + 0,2x = 50 + (x − 5) → x = 6,25; sol: −0,2x = −(x − 5)/1,5 → x = 7,142857
    assert!((c.design.last().unwrap()[0] - 6.25).abs() < 1e-9 && (c.design[0][0] + 50.0 / 7.0).abs() < 1e-9, "{:?}", c.design);
    // üçgen alanlar: tabanı 5 m, uç kotu farkı 1 m olan üçgen + şev üçgeni
    assert!((c.area.cut - 1.25 * 5.0 / 2.0).abs() < 1e-9 && (c.area.fill - (50.0 / 7.0 * 0.2) * 5.0 / 2.0).abs() < 1e-9, "{:?}", c.area);
}

/// Yüzeyin dışına taşan yol sessizce eksik hesaplanmaz.
#[test]
fn sections_off_the_surface_are_counted() {
    let t = terrain([200.0, 40.0], 10.0, |_, _| 50.0);
    let r = road(&[[0.0, 0.0], [150.0, 0.0]], &[(0.0, 30.0), (150.0, 30.0)]);
    let k = table(&design(&r, &t), &t);
    assert_eq!(k.open, k.rows.len());
    assert!(k.missing > 0 && k.missing < k.rows.len());
    assert!(k.rows[0].toes.iter().all(|t| t.is_nan()));
}

/// En kesit yöntemi, tasarımı her ızgara noktasında eksene en yakın yerden hesaplayan plan ızgarasıyla aynı hacmi verir
/// (dalgalı zemin, kurp, düşey kurp). Kurp düzeltmesi olmadan fark belirgin, onunla yok denecek kadar azdır.
#[test]
fn volume_agrees_with_a_plan_grid() {
    let f = |x: f64, y: f64| 100.0 + 0.05 * y + 4.0 * (x / 60.0).sin() + 1.5 * (y / 25.0).cos();
    let t = terrain([700.0, 700.0], 5.0, f);
    let mut r = road(&[[0.0, -100.0], [250.0, -100.0], [330.0, 150.0]], &[(0.0, 97.0), (180.0, 104.0), (440.0, 99.0)]);
    (r.pis[1].r, r.pis[1].ls, r.interval) = (Some(90.0), Some(30.0), Some(1.0));
    let d = design(&r, &t);
    let plain = table(&d, &t);
    r.curve_correction = true;
    let d = design(&r, &t);
    let corrected = table(&d, &t);
    assert_eq!((corrected.open, corrected.missing), (0, 0));

    // eksen noktaları sık; her ızgara noktası için en yakın eksen parçası
    let length = d.alignment.length;
    let axis: Vec<[f64; 2]> = (0..=(length * 2.0) as usize).map(|i| d.alignment.at(i as f64 * 0.5).p).collect();
    let (mut cut, mut fill) = (0.0, 0.0);
    let h = 0.5;
    let half = 5.0;
    for i in 0..1000 {
        for j in 0..800 {
            let (x, y) = (-60.0 + (i as f64 + 0.5) * h, -170.0 + (j as f64 + 0.5) * h);
            let near = |p: &[f64; 2]| (p[0] - x).powi(2) + (p[1] - y).powi(2);
            // kaba arama, sonra doğru üstünde inceltme
            let Some((k, _)) = axis.iter().enumerate().step_by(8).map(|(k, p)| (k, near(p))).min_by(|a, b| a.1.total_cmp(&b.1)) else {
                continue;
            };
            if near(&axis[k]) > 60.0 * 60.0 {
                continue;
            }
            let k = (k.saturating_sub(8)..(k + 9).min(axis.len())).min_by(|a, b| near(&axis[*a]).total_cmp(&near(&axis[*b]))).unwrap();
            let at = d.alignment.at(k as f64 * 0.5);
            let along = (x - at.p[0]) * at.u[0] + (y - at.p[1]) * at.u[1];
            let s = k as f64 * 0.5 + along;
            if !(0.0..=length).contains(&s) {
                continue;
            }
            let at = d.alignment.at(s);
            let off = ((x - at.p[0]) * at.u[1] - (y - at.p[1]) * at.u[0]).abs();
            let (z, g) = (d.profile.z(s), t.z_at(x, y));
            let dh = if off <= half {
                g - z
            } else {
                // şev bölgesi: zemin kazı şevinin üstünde ya da dolgu şevinin altında
                let (up, down) = (z + (off - half), z - (off - half) / 1.5);
                if g > up {
                    g - up
                } else if g < down {
                    g - down
                } else {
                    0.0
                }
            };
            if dh > 0.0 {
                cut += dh * h * h;
            } else {
                fill -= dh * h * h;
            }
        }
    }
    let rel = |a: f64, b: f64| ((a - b) / b).abs();
    eprintln!("ızgara {cut:.1} {fill:.1}; düzeltmeli {:.1} {:.1}; düz {:.1} {:.1}", corrected.cut, corrected.fill, plain.cut, plain.fill);
    assert!(cut > 1000.0 && fill > 1000.0);
    assert!(rel(corrected.cut, cut) < 0.001 && rel(corrected.fill, fill) < 0.001);
    assert!(rel(plain.cut, cut) + rel(plain.fill, fill) > rel(corrected.cut, cut) + rel(corrected.fill, fill));
}

/// Örneklemesiz zemin kesiti, noktadan okunan kotla her yerde aynıdır; delik ve kenar üstünden geçiş dahil.
#[test]
fn ground_line_is_exact() {
    let f = |x: f64, y: f64| 100.0 + 5.0 * (x / 17.0).sin() * (y / 13.0).cos();
    let whole = terrain([300.0, 200.0], 7.0, f);
    let mut b = Builder::default();
    for k in 0..whole.m.triangle_count() {
        let c = whole.m.corners(k).map(|v| whole.m.world(v));
        let hole = c.iter().all(|p| (p[0] - 20.0).hypot(p[1]) < 30.0);
        if !hole {
            b.add(c, 0).unwrap();
        }
    }
    let t = Tin::new(b.build().unwrap());
    let edge = -100.0 + 7.0 * 10.0;
    for (a, b) in
        [([-120.0, -80.0], [210.0, 70.0]), ([edge, -120.0], [edge, 120.0]), ([90.0, 40.0], [-60.0, -44.0]), ([-90.0, 5.0], [150.0, 5.0])]
    {
        let line = analysis::ground_line(&t, a, b);
        let l = f64::hypot(b[0] - a[0], b[1] - a[1]);
        assert!(line.windows(2).all(|w| w[1][0] >= w[0][0]));
        for i in 1..2000 {
            // üçgen kenarına tam denk gelmesin
            let d = l * (i as f64 + 0.371) / 2001.0;
            let z = t.z_at(a[0] + (b[0] - a[0]) * d / l, a[1] + (b[1] - a[1]) * d / l);
            let k = line.partition_point(|p| p[0] <= d);
            let got = if k == 0 || k == line.len() {
                f64::NAN
            } else {
                let (p, q) = (line[k - 1], line[k]);
                p[1] + (q[1] - p[1]) * (d - p[0]) / (q[0] - p[0])
            };
            assert!((z - got).abs() < 1e-6 || z.is_nan() && got.is_nan(), "{a:?} {d}: {z} {got}");
        }
    }
}

#[test]
fn sections_fall_on_round_stations() {
    let t = terrain([400.0, 40.0], 20.0, |_, _| 5.0);
    let mut r = road(&[[0.0, 0.0], [200.0, 0.0]], &[(12_345.5, 1.0), (12_545.5, 1.0)]);
    r.start = 12_345.5;
    let v = stations(&design(&r, &t));
    assert_eq!((&v[..3], v[v.len() - 1], v.len()), (&[0.0, 14.5, 34.5][..], 200.0, 12));
    // 12+400 = 12+510: 54,5 m'de atlar; sonraki kesitler yeni istasyonun katlarında, eşitliğin kendisinde de kesit var
    r.equations = vec![Equation { at: 12_400.0, ahead: 12_510.0 }];
    let v = stations(&design(&r, &t));
    assert_eq!((&v[..6], v[v.len() - 1]), (&[0.0, 14.5, 34.5, 54.5, 64.5, 84.5][..], 200.0));
}

#[test]
fn stations_include_the_main_points() {
    let t = terrain([400.0, 200.0], 10.0, |_, _| 50.0);
    let mut r = road(&[[0.0, 0.0], [150.0, 0.0], [220.0, 60.0]], &[(0.0, 50.0), (100.0, 53.0), (240.0, 50.0)]);
    (r.pis[1].r, r.pis[1].ls) = (Some(60.0), Some(20.0));
    r.pvis[1].l = Some(40.0);
    let d = design(&r, &t);
    let v = stations(&d);
    let c = d.alignment.curves[0];
    for s in [0.0, 20.0, 80.0, 120.0, c.ts, c.sc, c.cs, c.st, d.alignment.length] {
        assert!(v.iter().any(|q| (q - s).abs() < 0.011), "{s}: {v:?}");
    }
    assert!(v.windows(2).all(|w| w[1] > w[0]));
}

/// Zemin–tasarım kesişimi köşelere denk gelmeyince de alanlar doğrudur: kesişim x = 1'de, uçlar 6 ve −7,5714'te.
#[test]
fn crossing_between_vertices() {
    let t = terrain([400.0, 200.0], 10.0, |_, y| 50.0 - 0.2 * y);
    let r = road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, 50.2), (200.0, 50.2)]);
    let c = cross_section(&design(&r, &t), &t, 100.0);
    assert!((c.area.cut - 0.8 * 5.0 / 2.0).abs() < 1e-9 && (c.area.fill - 1.2 * (53.0 / 7.0 + 1.0) / 2.0).abs() < 1e-9, "{:?}", c.area);
}

/// Şev 0: dik duvar.
#[test]
fn zero_slope_is_a_wall() {
    let t = terrain([400.0, 200.0], 10.0, |_, _| 50.0);
    for (z, want) in [(46.0, [40.0, 0.0]), (52.0, [0.0, 20.0])] {
        let r = Road { cut_slope: Some(0.0), fill_slope: Some(0.0), ..road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, z), (200.0, z)]) };
        let c = cross_section(&design(&r, &t), &t, 100.0);
        assert!((c.area.cut - want[0]).abs() < 0.1 && (c.area.fill - want[1]).abs() < 0.1, "{:?}", c.area);
        assert!(!c.ends.contains(&End::Open));
    }
}

/// Merkezi kurbun merkezinde olan koni zeminde kesit kurp boyunca aynıdır; hacim Pappus–Guldin ile kapalı formüldür:
/// kazı üçgeni (0; 5; 6,25), dolgu üçgeni (0; 5; 7,1429), ağırlık merkezleri tabanların ortalaması.
#[test]
fn curve_correction_by_hand() {
    // sol kurp: merkez (100, 60), R = 60
    let t = terrain([320.0, 300.0], 1.0, |x, y| 50.0 + 0.2 * ((x - 100.0).hypot(y - 60.0) - 60.0));
    let mut r = road(&[[0.0, 0.0], [160.0, 0.0], [160.0, 140.0]], &[(0.0, 50.0), (250.0, 50.0)]);
    (r.pis[1].r, r.pis[1].ls, r.interval, r.curve_correction) = (Some(60.0), Some(0.0), Some(2.0), true);
    let d = design(&r, &t);
    let c = d.alignment.curves[0];
    let k = table(&d, &t);
    let (mut cut, mut fill, mut length) = (0.0, 0.0, 0.0);
    for w in k.rows.windows(2).filter(|w| w[0].s >= c.sc - 1e-6 && w[1].s <= c.cs + 1e-6) {
        cut += w[1].cut_volume;
        fill += w[1].fill_volume;
        length += w[1].s - w[0].s;
    }
    assert!((length - 60.0 * std::f64::consts::FRAC_PI_2).abs() < 0.02, "{length}");
    let toe = 50.0 / 7.0;
    let want = [3.125 * length * (1.0 + 11.25 / 3.0 / 60.0), 0.5 * toe * length * (1.0 - (5.0 + toe) / 3.0 / 60.0)];
    assert!((cut / want[0] - 1.0).abs() < 0.005 && (fill / want[1] - 1.0).abs() < 0.005, "{cut} {fill} {want:?}");
}
