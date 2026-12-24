//! Ağ dengelemesi, yayımlanmış örneklerle: Ghilani (2010), Adjustment Computations, 5. baskı; sonuçlar Lösler ve ark.,
//! "Geodetic Network Adjustment Examples" (Universität Stuttgart) çizelgelerinden.

use pegax_survey::net::{adjust, level, Fault, Obs, Rise, Seen};
use pegax_survey::{lsq, GON};

#[test]
fn horizontal_network_of_ghilani_16_2() {
    let [q, r, s, t] = [0usize, 1, 2, 3];
    let xy = [[1000.0, 1000.0], [1003.06, 2640.01], [2323.07, 2638.47], [2661.75, 1096.07]];
    let mut obs = vec![Obs { seen: Seen::Azimuth { from: q, to: r }, value: 0.118_672_8 * GON, sigma: 0.31e-6 * GON }];
    for (from, to, value, mm) in [
        (q, r, 1640.0160, 26.0),
        (q, s, 2105.9620, 29.0),
        (r, s, 1320.0010, 24.0),
        (r, t, 2266.0350, 30.0),
        (s, t, 1579.1230, 25.0),
        (t, q, 1664.5240, 26.0),
    ] {
        obs.push(Obs { seen: Seen::Distance { from, to }, value, sigma: mm / 1000.0 });
    }
    for (at, from, to, gon, mgon) in [
        (q, r, s, 43.126_759_3, 1.2346),
        (q, s, t, 53.077_901_2, 1.2346),
        (q, t, r, 303.795_216_0, 1.3580),
        (r, q, s, 299.954_753_1, 1.4506),
        (r, s, t, 47.645_370_4, 1.3272),
        (r, s, q, 100.045_277_8, 1.3889),
        (s, r, t, 286.165_679_0, 1.4506),
        (s, q, r, 56.828_703_7, 1.3272),
        (s, t, q, 57.005_000_0, 1.2346),
        (t, s, q, 310.083_703_7, 1.3889),
        (t, r, s, 38.520_277_8, 1.2346),
    ] {
        obs.push(Obs { seen: Seen::Angle { at, from, to }, value: gon * GON, sigma: mgon / 1000.0 * GON });
    }
    let a = adjust(&xy, &[true, false, false, false], &obs).unwrap();
    // koordinatlar, standart sapmalar ve hata elipsleri (cm, gon)
    for (p, e, n, se, sn, el) in [
        (r, 1003.0572, 2640.0051, 0.001, 0.597, None),
        (s, 2323.0626, 2638.4742, 0.549, 0.660, Some([0.68, 0.52, 173.648])),
        (t, 2661.7386, 1096.0867, 0.590, 0.727, Some([0.77, 0.54, 29.094])),
    ] {
        assert!((a.xy[p][0] - e).abs() < 6e-5 && (a.xy[p][1] - n).abs() < 6e-5, "{p}: {:?}", a.xy[p]);
        let [xx, _, yy] = a.cov[p];
        assert!((xx.sqrt() * 100.0 - se).abs() < 1e-3 && (yy.sqrt() * 100.0 - sn).abs() < 1e-3, "{p}: {:?}", a.cov[p]);
        if let Some([big, small, turn]) = el {
            let g = lsq::ellipse(a.cov[p]);
            assert!(
                (g[0] * 100.0 - big).abs() < 6e-3 && (g[1] * 100.0 - small).abs() < 6e-3 && (g[2] / GON - turn).abs() < 0.1,
                "{p}: {g:?}"
            );
        }
    }
    assert_eq!(a.fit.dof, 12);
    assert!((a.fit.s0 - 0.352_616).abs() < 1e-5, "{}", a.fit.s0);
    // ilk ve beşinci kenar ile bir açının düzeltmesi, serbestlik payı ve τ değeri
    for (k, v, part, test) in [(1, -0.00807, 0.576, 1.16), (5, 0.00986, 0.597, 1.45), (15, 0.749e-3 * GON, 0.7218, 2.02)] {
        let (got, r) = (a.fit.v[k], a.fit.r[k]);
        let t = got.abs() / (a.fit.s0 * obs[k].sigma * r.sqrt());
        assert!((got - v).abs() < 2e-2 * v.abs() && (r - part).abs() < 1e-3 && (t - test).abs() < 0.01, "{k}: {got} {r} {t}");
    }
}

#[test]
fn levels_of_ghilani_12_6() {
    let line = |from, to, value, cm: f64| Rise { from, to, value, sigma: cm / 100.0 };
    let obs = [
        line(0, 1, 10.509, 0.6),
        line(0, 2, 15.881, 1.2),
        line(1, 2, 5.36, 0.4),
        line(1, 3, -3.167, 0.4),
        line(2, 3, -8.523, 0.5),
        line(3, 0, -7.348, 0.3),
    ];
    // 4 ile 5 arası ölçülü ama yüksekliği bilinen noktaya bağlı değil
    let mut all = obs.to_vec();
    all.push(line(4, 5, 1.0, 0.1));
    let h = level(&[Some(437.596), None, None, None, None, None], &all).unwrap();
    for (i, z, mm) in [(0, 437.596, 0.0), (1, 448.1087, 2.30), (2, 453.4685, 2.64), (3, 444.9436, 1.76)] {
        let (got, s) = h.z[i].unwrap();
        assert!((got - z).abs() < 6e-5 && (s * 1000.0 - mm).abs() < 6e-3, "{i}: {got} {s}");
    }
    assert_eq!((h.z[4], h.v[6]), (None, None));
    assert!((h.v[1].unwrap() + 0.00853).abs() < 6e-6);
}

/// Doğrultu kümeleri: kesin koordinatlardan üretilen ölçüler, bozuk yaklaşık değerlerden geri bulunur.
#[test]
fn directions_find_the_exact_place() {
    let real = [[1000.0, 1000.0], [1000.0, 1500.0], [1450.0, 1230.0], [1320.0, 820.0]];
    let mut obs = vec![];
    for (set, from) in [(0, 0usize), (1, 2), (2, 3)] {
        for to in (0..4).filter(|t| *t != from) {
            let t = pegax_survey::azimuth(real[from], real[to]);
            obs.push(Obs { seen: Seen::Direction { set, from, to }, value: t - 1.234 * (set + 1) as f64, sigma: 1e-5 });
        }
    }
    let rough = [real[0], real[1], [1455.0, 1236.0], [1313.0, 826.0]];
    let a = adjust(&rough, &[true, true, false, false], &obs).unwrap();
    for (p, q) in a.xy.iter().zip(&real) {
        assert!((p[0] - q[0]).abs() < 1e-7 && (p[1] - q[1]).abs() < 1e-7, "{p:?}");
    }
    // tek doğrultuyla nokta belirlenemez
    assert_eq!(adjust(&rough[..3], &[true, true, false], &obs[1..2]).unwrap_err(), Fault::Singular);
}
