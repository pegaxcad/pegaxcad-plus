use pegax_geoid::{undulation, Grid, Model};

/// Bağımsız denetim: NGA'nın 2,5' özgün EGM2008 ızgarası (`referans/proj_ornek.py geoit`). Düğümlerde yalnız cm yuvarlaması.
#[test]
fn egm2008_nodes_equal_the_original_grid() {
    let (mut n, mut outside) = (0, 0);
    for l in include_str!("egm2008.txt").lines() {
        let v: Vec<f64> = l.split(' ').map(|v| v.parse().unwrap()).collect();
        n += 1;
        let (got, model) = undulation(v[0], v[1]).unwrap();
        if model == Model::Egm2008 {
            outside += 1;
            assert!((got - v[2]).abs() < 0.0051, "{l}: {got}");
        }
    }
    assert!(n > 400 && outside > 390, "{n} {outside}");
}

/// Türkiye'de TG-20; EGM2008 ile farkı bütün ülkede 1,5 m'nin altında (bölgesel düşey datum farkı).
#[test]
fn tg20_covers_turkey() {
    let egm = Grid::egm08(include_bytes!("../../../kaynak/data/egm08.bin")).unwrap();
    for k in 0..2000 {
        let (lat, lon) = (36.0 + (k % 40) as f64 * 0.15, 26.0 + (k / 40) as f64 * 0.37);
        let (n, model) = undulation(lat, lon).unwrap();
        assert_eq!(model, Model::Tg20);
        assert!((n - egm.global(lat, lon).unwrap()).abs() < 1.5, "{lat} {lon} {n}");
    }
    // Ankara: N ≈ 37 m
    assert!((undulation(39.93, 32.86).unwrap().0 - 37.0).abs() < 1.0);
    assert_eq!(undulation(51.5, 0.0).unwrap().1.name(), "EGM2008");
}

#[test]
fn edges_and_damaged_files() {
    // boylam sarmaldır, kutup dışı enlem sınırlanır
    assert_eq!(undulation(10.0, 190.0), undulation(10.0, -170.0));
    assert_eq!(undulation(95.0, 0.0), undulation(90.0, 0.0));
    assert!(undulation(f64::NAN, 0.0).is_none() && undulation(0.0, f64::INFINITY).is_none());
    let tg = include_bytes!("../../../kaynak/data/tg20.bin");
    let eg = include_bytes!("../../../kaynak/data/egm08.bin");
    assert!(Grid::tg20(eg).is_none() && Grid::tg20(&tg[..tg.len() - 1]).is_none() && Grid::tg20(&tg[..20]).is_none());
    assert!(Grid::egm08(tg).is_none() && Grid::egm08(&eg[..eg.len() / 2]).is_none());
}
