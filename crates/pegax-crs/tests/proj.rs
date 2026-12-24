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
