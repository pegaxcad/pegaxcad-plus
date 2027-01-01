//! Bir projede birden çok yol: ayrı hesap, bağlanan uç, döngü, kaya yüzeyi, sabit kot.

use pegax_calc::alignment::Pi;
use pegax_calc::profile::Pvi;
use pegax_calc::road::{Link, Road, TypeRange};
use pegax_calc::slope::{SlopeRule, Stratum};
use pegax_model::Document;
use pegax_terrain::roads::paving;
use pegax_terrain::{Input, Named, NamedRoad, Settings, Source, Terrain};

/// Zemin katmanında z = 100 + x/50 düzlemi, kaya katmanında 4 m altı.
fn terrain() -> Terrain {
    let mut doc = Document::default();
    for (name, down) in [("ZEMIN", 0.0), ("KAYA", 4.0)] {
        let l = doc.add_layer(name, 0xFFFF_FFFF);
        for k in 0..121 {
            let (x, y) = ((k % 11) as f64 * 100.0 - 200.0, (k / 11) as f64 * 100.0 - 500.0);
            doc.push_point(l, [x, y, 100.0 + x / 50.0 - down], "", "");
        }
    }
    let mut d = pegax_model::tessellate(&doc, Default::default());
    Terrain::new(&doc, &mut d)
}
fn layer(t: &Terrain, name: &str) -> Option<u32> {
    let c = t.choices().into_iter().find(|c| c.layer == name).unwrap();
    serde_json::to_value(c.source).unwrap()["layer"].as_u64().map(|l| l as u32)
}
fn road(p: &[[f64; 2]], z: &[(f64, f64)]) -> Road {
    Road {
        pis: p.iter().map(|p| Pi { x: p[0], y: p[1], r: Some(0.0), ..Default::default() }).collect(),
        pvis: z.iter().map(|p| Pvi { s: p.0, z: p.1, l: Some(0.0), ..Default::default() }).collect(),
        lanes: Some(3.5),
        shoulder: Some(1.0),
        crossfall: Some(2.0),
        ..Default::default()
    }
}
fn settings(t: &Terrain) -> Settings {
    let named =
        |id, name: &str| Named { id, name: name.into(), inputs: vec![Input::Points { layer: layer(t, name) }], ..Default::default() };
    Settings {
        ground: Source::Named { id: 1 },
        surfaces: vec![named(1, "ZEMIN"), named(2, "KAYA")],
        road_id: 1,
        road_name: "Ana".into(),
        road: Some(road(&[[0.0, 0.0], [600.0, 0.0]], &[(0.0, 101.0), (600.0, 113.0)])),
        roads: vec![NamedRoad { id: 2, name: "Yan".into(), road: road(&[[300.0, -4.5], [300.0, -300.0]], &[(0.0, 50.0), (295.5, 106.0)]) }],
        ..Default::default()
    }
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} beklenen {b}");
}

#[test]
fn a_linked_end_follows_the_main_road() {
    let t = terrain();
    let mut s = settings(&t);
    let r = t.update(&s);
    assert_eq!(r.roads.iter().map(|r| (r.id, &r.name[..])).collect::<Vec<_>>(), [(1, "Ana"), (2, "Yan")]);
    let alone = r.roads[1].clone();
    near(t.works_of(Some(2)).unwrap().design().profile.z(0.0), 50.0);
    // bağ: ana yolun 0+300'ünde sağ kenar: 107 − %2 · 4,5
    s.roads[0].road.links = vec![Link { road: 1, end: false, grade: 10.0 }];
    let r = t.update(&s);
    let side = |t: &Terrain, x: f64| t.works_of(Some(2)).unwrap().design().profile.z(x);
    near(side(&t, 0.0), 107.0 - 0.09);
    // eğim kaplamanın eğimini sürdürür
    assert!(((side(&t, 0.001) - side(&t, 0.0)) / 0.001 + 0.02).abs() < 1e-5);
    assert!(r.roads[1].cut != alone.cut);
    let before = r.roads[0].clone();
    // ana yol değişince bağlı uç yenilenir
    s.road.as_mut().unwrap().pvis[1].z += 2.0;
    let r = t.update(&s);
    near(side(&t, 0.0), 108.0 - 0.09);
    assert!(r.roads[0].fill != before.fill && r.road_changed);
    // yan yol değişince ana yol hesaplanmaz: sonucu aynı nesnedir
    let kept = t.works().unwrap().works;
    s.roads[0].road.pvis[1].z = 110.0;
    t.update(&s);
    assert!(std::sync::Arc::ptr_eq(&kept, &t.works().unwrap().works));
    // ana yol da yan yola bağlanırsa döngü: söylenir, bağ uygulanmaz, iki yol da kurulur
    s.road.as_mut().unwrap().links = vec![Link { road: 2, end: true, grade: 0.0 }];
    let r = t.update(&s);
    assert_eq!(r.roads.iter().filter(|r| r.cycle).count(), 1);
    assert!(r.roads.iter().all(|r| r.length > 0.0));
    s.road.as_mut().unwrap().links.clear();
    assert!(t.update(&s).roads.iter().all(|r| !r.cycle));
    // çalışılan yol değişir: aynı iki yol, aynı sonuç
    let want: Vec<_> = t.update(&s).roads.iter().map(|r| (r.cut, r.fill)).collect();
    let other = std::mem::take(&mut s.roads[0]);
    s.roads[0] = NamedRoad { id: s.road_id, name: s.road_name.clone(), road: s.road.take().unwrap() };
    (s.road_id, s.road_name, s.road) = (other.id, other.name, Some(other.road));
    let r = t.update(&s);
    for (r, w) in r.roads.iter().zip(want) {
        near(r.cut, w.0);
        near(r.fill, w.1);
    }
    // bağlanılan yol silinince kot yolun kendisinindir
    s.roads.clear();
    t.update(&s);
    near(t.works().unwrap().design().profile.z(0.0), 50.0);
    assert_eq!(s.next_road(), 3);
}

#[test]
fn main_road_surface_is_read_across() {
    let t = terrain();
    let s = settings(&t);
    t.update(&s);
    let w = t.works().unwrap();
    // 0+100'de 103; 2 m solda −4 cm, sola giderken 100'de 2 iner
    let [z, g] = paving(w.design(), [100.0, 2.0], [0.0, 1.0]);
    near(z, 103.0 - 0.04);
    near(g, -0.02);
    near(paving(w.design(), [100.0, 0.0], [1.0, 0.0])[1], 0.02);
}

#[test]
fn rock_from_a_named_surface_and_the_strip() {
    let t = terrain();
    let mut s = settings(&t);
    let r = s.road.as_mut().unwrap();
    // 2 m altta: kazı 8 m; kaya 4 m derinde
    r.pvis = [(0.0, 92.0), (600.0, 104.0)].map(|(s, z)| Pvi { s, z, l: Some(0.0), ..Default::default() }).to_vec();
    r.strata = vec![Stratum { name: "Kaya".into(), depth: 99.0, surface: Some(2) }];
    let rule = |layer, slope, step| SlopeRule { cut: true, layer: Some(layer), slope, step, ..Default::default() };
    r.slope_rules = vec![rule(1, 0.5, 1.0), rule(0, 1.0, 0.0), SlopeRule { slope: 1.5, ..Default::default() }];
    let a = t.update(&s).roads[0].cut;
    let strip = t.slope_strip(None).unwrap();
    assert!(strip.rows.iter().all(|r| r.rules == [vec![0, 1], vec![0, 1]] && r.cut == [true; 2]));
    assert!((strip.classes.iter().sum::<f64>() - a).abs() < 1e-6 * a);
    // düz zeminde aynı derinlik aynı hacimdir
    s.road.as_mut().unwrap().strata[0] = Stratum { name: "Kaya".into(), depth: 4.0, surface: None };
    assert!((t.update(&s).roads[0].cut - a).abs() < 1e-6 * a);
}

#[test]
fn fixed_level_grade_and_section_types() {
    let t = terrain();
    let mut s = settings(&t);
    let r = s.road.as_mut().unwrap();
    r.pvis = [(0.0, 101.0), (300.0, 104.0), (600.0, 113.0)].map(|(s, z)| Pvi { s, z, k: Some(20.0), ..Default::default() }).to_vec();
    // K = 20, cebirsel fark %2 → 40 m
    let z = |t: &Terrain, s: f64| t.works().unwrap().design().profile.z(s);
    t.update(&s);
    near(t.works().unwrap().design().profile.pvis[1].l.unwrap(), 40.0);
    s.road.as_mut().unwrap().fixed = vec![[320.0, 106.0], [0.0, 101.5]];
    t.update(&s);
    assert!((z(&t, 320.0) - 106.0).abs() < 1e-3 && (z(&t, 0.0) - 101.5).abs() < 1e-3);
    // kilitli eğim: sondaki kol %4 kalır
    s.road.as_mut().unwrap().pvis[1].grade = Some(4.0);
    t.update(&s);
    let d = t.works().unwrap();
    near(d.design().profile.grade(1), 0.04);
    assert!((z(&t, 320.0) - 106.0).abs() < 1e-3);
    // noktadan çok sabit kot: nedeni söylenir
    s.road.as_mut().unwrap().fixed = (0..5).map(|i| [i as f64 * 100.0, 100.0 + (i * i) as f64]).collect();
    assert!(serde_json::to_string(&t.update(&s).road.unwrap().problems).unwrap().contains("fixedLevel"));
    // tip kesit: 200–400 arası şerit 7, 50 m'de geçiş; platform kenarı
    let r = s.road.as_mut().unwrap();
    (r.fixed, r.types) =
        (vec![], vec![TypeRange { s0: 200.0, s1: 400.0, transition: 50.0, lanes: Some(7.0), shoulder: Some(2.0), ..Default::default() }]);
    t.update(&s);
    let w = t.works().unwrap();
    let edge = |s: f64| w.design().half_width(&w.design().sides(s)[1]);
    for (s, e) in [(100.0, 4.5), (225.0, 6.75), (300.0, 9.0), (425.0, 6.75), (500.0, 4.5)] {
        near(edge(s), e);
    }
}
