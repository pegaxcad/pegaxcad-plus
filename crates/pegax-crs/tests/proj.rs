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

fn rows(text: &str) -> Vec<Vec<f64>> {
    text.lines().map(|l| l.split(' ').map(|x| x.parse().unwrap()).collect()).collect()
}

/// Kenarları çizimde düz çokgenin elipsoitteki alanı, Karney'nin jeodezik çokgen alanıyla (`proj_ornek.py alan`).
#[test]
fn ellipsoid_areas_match_geodesic_polygons() {
    for v in rows(include_str!("alan.txt")) {
        let ring: Vec<[f64; 2]> = v[2..].chunks(2).map(|p| [p[0], p[1]]).collect();
        let c = pegax_crs::by_epsg(v[0] as i32).unwrap();
        let got = c.ellipsoid_area(&ring).unwrap();
        // 1 km²'de 1e-3 m²; büyükte bağıl
        assert!((got - v[1]).abs() < 1e-3 * (v[1] / 1e6).max(1.0), "{}: {got} {}", v[0], v[1]);
        let back: Vec<_> = ring.iter().rev().copied().collect();
        assert!((c.ellipsoid_area(&back).unwrap() + got).abs() < 1e-3);
    }
}

/// T15.06: uzunluk ölçeği orta meridyende ve dilim kenarında, PROJ'un türeviyle.
#[test]
fn point_scales_match() {
    let mut worst = 0f64;
    for v in rows(include_str!("olcek.txt")) {
        let got = pegax_crs::by_epsg(v[0] as i32).unwrap().point_scale([v[1], v[2]]).unwrap();
        worst = worst.max((got - v[3]).abs());
        assert!((got - v[3]).abs() < 1e-9, "{v:?} {got}");
    }
    println!("{worst:e}");
}

/// Seçilen datum parametreleri, PROJ'un helmert işlemiyle (`proj_ornek.py datum`).
#[test]
fn chosen_datum_shifts_match() {
    for v in rows(include_str!("datum.txt")) {
        let s = pegax_crs::datum::by_code(v[0] as i32).unwrap();
        let c = pegax_crs::by_epsg(v[1] as i32).unwrap();
        assert!(c.shifts().iter().any(|x| x.code == s.code), "{} {}", c.name, s.code);
        let g = c.with_shift(s.shift.clone()).inverse(v[2], v[3]);
        let off = ((g[0] - v[4]) * 111_000.0).hypot((g[1] - v[5]) * 111_000.0);
        assert!(off < 1e-3, "{v:?} {g:?} {off}");
    }
    // seçilmezse kütüphaneninki: Türkiye'de EPSG:1784
    let c = pegax_crs::by_epsg(2320).unwrap();
    assert_eq!(c.shift(), Some(&pegax_crs::datum::by_code(1784).unwrap().shift));
}

/// T15.02: yayımlanmış ED50 noktası (IOGP 373-7-2, “Geocentric Translations” örneği; Kuzey Denizi, 84.87 / 96.49 / 116.95 m).
/// Örnekteki 73 m yükseklik burada 0 alınır: yatay etkisi 1 mm dolayındadır.
#[test]
fn published_ed50_point() {
    let dms = |d: f64, m: f64, s: f64| d + m / 60.0 + s / 3600.0;
    let shift = pegax_crs::library::Helmert { frame: false, t: [-84.87, -96.49, -116.95], r: [0.0; 3], ds: 0.0, accuracy: -1.0 };
    let ed50 = pegax_crs::by_epsg(23031).unwrap().with_shift(shift);
    let [e, n] = ed50.forward(dms(53.0, 48.0, 33.82), dms(2.0, 7.0, 46.38));
    let g = ed50.own_place(e, n);
    let off = [(g[0] - dms(53.0, 48.0, 36.565)) * 111_300.0, (g[1] - dms(2.0, 7.0, 51.477)) * 65_800.0];
    assert!(off[0].hypot(off[1]) < 0.02, "yayımlanan değer 0.001 saniyeyle (3 cm) yazılı: {off:?}");
    // aynı ikili yer merkezli koordinatla da yayımlanmıştır
    let b = ed50.shift().unwrap().inverse([3_771_793.97, 140_253.34, 5_124_304.35]);
    for (b, want) in b.iter().zip([3_771_878.84, 140_349.83, 5_124_421.30]) {
        assert!((b - want).abs() < 0.0051, "{b} ≠ {want}");
    }
}
