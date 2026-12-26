//! Arazi çalışması gerçek çizimlerde: kaynaklar, zincirin yalnız etkilenen kısmının hesaplanması, sonuçların tutarlılığı.

use pegax_model::document::{Common, Document, Kind, NameId};
use pegax_terrain::{Reference, Settings, Shade, Source, Terrain};
use std::path::Path;
use std::sync::Arc;

fn open(name: &str) -> Terrain {
    let doc = pegax_io::read_file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata").join(name)).unwrap();
    Terrain::new(&doc, &mut pegax_model::tessellate(&doc, Default::default()))
}

const ALL: Source = Source::Triangles { layer: None };
const POINTS: Source = Source::Points { layer: None };

#[test]
fn only_affected_results_change() {
    let t = open("Ucgen_Model.NCZ");
    let all = t.choices().iter().find(|c| matches!(c.source, Source::Triangles { .. })).unwrap().clone();
    assert_eq!(all.count, 981);
    let mut s = Settings::default();
    assert!(t.update(&s).surface.is_none() && t.overlay().segment_count() == 0);

    s.ground = all.source;
    let r = t.update(&s);
    let info = r.surface.clone().unwrap();
    assert_eq!((info.triangles, info.vertices), (981, 529));
    assert!(r.overlay_changed && r.volume.is_none() && r.quality.is_none() && r.contours > 0 && r.interval == 1.0);
    assert!((info.slope_areas.iter().sum::<f64>() - info.area).abs() < 1e-6 * info.area);
    let first = t.overlay();
    assert!(first.texts.iter().any(|x| x.text == "965"), "ana eğri yazısı");
    assert!(!t.update(&s).overlay_changed);

    // referans kot: hacim gelir, ekran yenilenmez
    s.reference = Reference::Level { z: 970.0 };
    let r = t.update(&s);
    let v = r.volume.unwrap();
    assert!(!r.overlay_changed && Arc::ptr_eq(&first, &t.overlay()));
    assert!(v.cut > 0.0 && v.fill > 0.0 && (v.area - info.area).abs() < 0.01 * info.area);
    s.reference = Reference::Level { z: 971.0 };
    let w = t.update(&s).volume.unwrap();
    assert!(((v.cut - v.fill) - (w.cut - w.fill) - v.area).abs() < 1e-6 * v.area, "1 m kot farkı = alan × 1 m");

    // aralık: yalnız eğriler; üçgenler ve kalite: yalnız bindirme
    s.interval = Some(0.5);
    let r2 = t.update(&s);
    assert!(r2.overlay_changed && r2.contours > r.contours && r2.surface == r.surface);
    let n = t.overlay().segment_count();
    s.show_triangles = true;
    t.update(&s);
    assert_eq!(t.overlay().segment_count(), n + 981 + 529 + 1 - 2, "Euler: kenar = üçgen + köşe − 1 (tek parça, deliksiz yüzey)");
    // boyama: yalnız bindirme; sınıfların alanı yüzeyin alanıdır ve dolgular onlarla aynıdır
    for shade in [Shade::Slope, Shade::Aspect] {
        s.shade = shade;
        let r = t.update(&s);
        let i = r.surface.unwrap();
        let areas = if shade == Shade::Slope { i.slope_areas.to_vec() } else { i.aspect_areas.to_vec() };
        assert!(r.overlay_changed && (areas.iter().sum::<f64>() - i.area).abs() < 1e-6 * i.area);
        let d = t.overlay();
        for (k, a) in areas.iter().enumerate() {
            let tris = d.fills.iter().filter(|f| f.layer == 5 + k as u32).flat_map(|f| &f.tris);
            let sum: f64 =
                tris.map(|t| t.map(f64::from)).map(|[a, b, c, d, e, f]| ((c - a) * (f - b) - (e - a) * (d - b)).abs() / 2.0).sum();
            assert!((sum - a).abs() < 1e-3 * i.area, "{shade:?} {k}: {sum} ≠ {a}");
        }
    }
    s.shade = Shade::None;
    t.update(&s);
    assert!(t.overlay().fills.is_empty());
    s.quality = true;
    let q = t.update(&s).quality.unwrap();
    assert!(q.thin > 0 && !t.overlay().fills[0].tris.is_empty());
    // üçgen kaynağını etkilemeyen ayarlar yüzeyi yeniden kurdurmaz
    (s.breaklines, s.max_edge) = (true, 5.0);
    assert!(!t.update(&s).overlay_changed);
    // aynı yüzeyle karşılaştırma: sıfır
    s.reference = Reference::Surface { source: all.source };
    let v = t.update(&s).volume.unwrap();
    assert_eq!((v.cut, v.fill), (0.0, 0.0));
    s.interval = Some(1e-9);
    assert!(t.update(&s).too_many_contours);
    s.ground = Source::None;
    let r = t.update(&s);
    assert!(r.surface.is_none() && r.volume.is_none() && r.overlay_changed && t.at(0.0, 0.0).is_none());
}

#[test]
fn surface_from_survey_points() {
    let t = open("REVIZYON_1000_3-SON.dxf");
    assert!(t.choices().iter().all(|c| matches!(c.source, Source::Points { .. })));
    let mut s = Settings { ground: t.choices()[0].source, breaklines: true, ..Default::default() };
    let whole = t.update(&s).surface.unwrap();
    // 2593 noktanın çoğu aynı yerde ve kotta: 973 ayrı nokta
    assert_eq!((whole.vertices, whole.triangles, whole.duplicates), (973, 1919, 38));
    s.max_edge = 50.0;
    let trimmed = t.update(&s).surface.unwrap();
    assert!(trimmed.area < whole.area && trimmed.triangles < whole.triangles);
    // tek katman, bütünün altkümesidir
    if let Some(one) = t.choices().iter().find(|c| matches!(c.source, Source::Points { layer: Some(_) })) {
        s.ground = one.source;
        assert!(t.update(&s).surface.unwrap().vertices <= whole.vertices);
    }
}

/// 3B çoklu çizgi kırıklık hattı olur; mm'li kot f32'den geçerken bozulmaz.
#[test]
fn polylines_are_breaklines_and_heights_stay_exact() {
    let mut doc = Document::default();
    doc.ensure_layer0();
    let mut c = Common {
        layer: doc.intern("NOKTA"),
        color: 256,
        true_color: None,
        lineweight: None,
        linetype: NameId::NONE,
        linetype_scale: 1.0,
        flags: 0,
        normal: [0.0, 0.0, 1.0],
        elevation: 0.0,
    };
    let e = &mut doc.entities;
    for (k, [x, y, z]) in [[0.0, 0.0, 955.123], [100.0, 0.0, 955.123], [100.0, 40.0, 955.123], [0.0, 40.0, 955.123]].iter().enumerate() {
        e.push_fs(&[500_000.0 + x, 4_400_000.0 + y, *z]);
        e.push_str(None);
        e.push_str(None);
        e.finish(Kind::Point, &c, k as u32);
    }
    c.layer = doc.intern("ŞEV");
    let e = &mut doc.entities;
    for x in [1.0, 99.0] {
        e.push_fs(&[500_000.0 + x, 4_400_020.0, 960.0, 0.0]);
    }
    [8, 0, 0, 0, 0].iter().for_each(|i| e.push_i(*i));
    e.finish(Kind::Polyline, &c, 9);
    let t = Terrain::new(&doc, &mut pegax_model::tessellate(&doc, Default::default()));
    let all = &t.choices()[0];
    assert_eq!((all.source, all.count, all.lines), (POINTS, 6, 1));
    let mut s = Settings { ground: POINTS, breaklines: true, ..Default::default() };
    let r = t.update(&s).surface.unwrap();
    assert_eq!((r.failed_breaklines, r.z_min), (0, 955.123));
    let ridge = |t: &Terrain| t.at(500_050.0, 4_400_020.0).unwrap().z;
    assert!((ridge(&t) - 960.0).abs() < 1e-9);
    // yamaç 4.877 m / 20 m; güneye bakar (200 grad)
    let spot = t.at(500_050.0, 4_400_010.0).unwrap();
    assert!((spot.slope.unwrap() - 24.385).abs() < 1e-6 && (spot.aspect.unwrap() - 200.0).abs() < 1e-6, "{spot:?}");
    assert!(t.at(499_999.0, 4_400_010.0).is_none());
    // sınırın içindeki kazı: y boyunca 5.123'ten 10'a çıkan prizma, 80 m
    let mut b = Settings { reference: Reference::Level { z: 950.0 }, ..s.clone() };
    let at = |x: f64, y: f64| [500_000.0 + x, 4_400_000.0 + y];
    b.boundary = vec![at(10.0, 0.0), at(90.0, 0.0), at(90.0, 20.0), at(10.0, 20.0)];
    let v = t.update(&b).volume.unwrap();
    assert!((v.cut - 80.0 * 20.0 * (5.123 + 10.0) / 2.0).abs() < 1e-6 && (v.area - 1600.0).abs() < 1e-6 && v.fill == 0.0, "{v:?}");
    // üçgen sınır: kesit alanının x boyunca doğrusal azalan payı
    b.boundary.pop();
    let tri = t.update(&b).volume.unwrap();
    // ∫ (5.123 + 0.24385·y)·(80 − 4·y) dy, y: 0–20
    assert!((tri.cut - (5.123 * 800.0 + 0.24385 * (40.0 * 400.0 - 4.0 / 3.0 * 8000.0))).abs() < 1.0, "{tri:?}");
    let h = t.heights(&[at(50.0, 20.0), at(-5.0, 0.0)]);
    assert!((h[0].unwrap() - 960.0).abs() < 1e-9 && h[1].is_none());
    // kırıklık hattı kapatılınca yalnız nokta yüzeyi değişir
    s.breaklines = false;
    t.update(&s);
    s.ground = ALL;
    assert!(t.update(&s).surface.is_none());
}
