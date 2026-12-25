//! Bağımsız denetim: PROJ 9 ile üretilmiş değerler (`referans/proj_ornek.py`). Kotlin hakemi ortak bir hatayı göstermez.

#[test]
fn projections_agree_with_proj() {
    let mut methods = std::collections::BTreeMap::new();
    let (mut points, mut worst) = (0, 0f64);
    for l in include_str!("proj.txt").lines() {
        let v: Vec<f64> = l.split(' ').map(|v| v.parse().unwrap()).collect();
        let c = pegax_crs::by_epsg(v[0] as i32).unwrap();
        let p = c.forward(v[1], v[2]);
        let off = (p[0] - v[3]).hypot(p[1] - v[4]);
        assert!(off < 2e-4, "{l}: {} {p:?}", c.name);
        let g = c.inverse(v[3], v[4]);
        // Dönüşüm iki boyutludur: datumlar arası yükseklik atılır (öteleme² / R). Helmert'in tersi de (PROJ'daki gibi)
        // devrik matristir (dönüklük² · R). Gidiş-dönüş bu kadar açılır.
        let norm = |v: [f64; 3]| v.iter().map(|x| x * x).sum::<f64>();
        let h = c.def().and_then(|d| d.helmert.as_ref());
        let limit = 1e-3 + h.map_or(0.0, |h| norm(h.t) / 6.4e6 + norm(h.r.map(|r| (r / 3600.0).to_radians())) * 6.4e6);
        let (dy, dx) = ((g[0] - v[1]) * 111_000.0, ((g[1] - v[2] + 540.0).rem_euclid(360.0) - 180.0) * 111_000.0 * v[1].to_radians().cos());
        assert!(dx.hypot(dy) < limit, "{l}: {} {g:?}", c.name);
        worst = worst.max(dx.hypot(dy));
        *methods.entry(c.def().map_or("UTM", |d| &d.method)).or_insert(0) += 1;
        points += 1;
    }
    println!("gidiş-dönüş en çok {worst:.4} m");
    assert!(points > 1500 && methods.len() == 14, "{points} {methods:?}");
}

/// Arazi uzunluğu: elipsoitte Karney jeodeziği, sonra Euler eğrilik yarıçapıyla `h`'ye çıkarılmış boy (`proj_ornek.py uzunluk`).
#[test]
fn ground_lengths_match_geodesics() {
    let mut worst = 0f64;
    for l in include_str!("uzunluk.txt").lines() {
        let v: Vec<f64> = l.split(' ').map(|x| x.parse().unwrap()).collect();
        let [epsg, e0, n0, e1, n1, h, want] = v[..] else { panic!("{l}") };
        let c = pegax_crs::by_epsg(epsg as i32).unwrap();
        let grid = (e1 - e0).hypot(n1 - n0);
        let got = grid * c.ground_factor([e0, n0], [e1, n1], h).unwrap();
        // dosyadaki koordinatlar 0,1 mm'ye yuvarlıdır
        assert!((got - want).abs() < 2e-4 + want * 1e-8, "{l}: {got}");
        worst = worst.max((got - want).abs() / want.max(1000.0));
    }
    println!("en büyük bağıl fark {worst:e}");
    // TM30'un orta meridyeninde, elipsoit üstünde ölçek 1'dir
    let tm = pegax_crs::by_epsg(5254).unwrap();
    assert!((tm.ground_factor([5e5, 4.4e6], [5e5, 4.401e6], 0.0).unwrap() - 1.0).abs() < 1e-9);
}
