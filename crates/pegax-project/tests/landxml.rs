//! Açık LandXML çizimin yüzeyini ve yolunu LandXML, DWG ve NCZ olarak kaydetme.

use pegax_terrain::{Settings, Source, Terrain};

#[test]
fn save_surface_and_road() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/sentetik.xml");
    let doc = pegax_io::read_file(root.as_ref()).unwrap();
    let mut d = pegax_model::tessellate(&doc, Default::default());
    let layer = d.layers.iter().position(|l| l.name.starts_with("Arazi")).unwrap() as u32;
    let t = Terrain::new(&doc, &mut d);
    let choices = t.choices();
    let names: Vec<_> = choices.iter().take(4).map(|c| &c.layer[..]).collect();
    assert_eq!(names, ["Arazi & _halihazır_", "Proje", "Yüzey 3", ""]);
    let ground = t.choices().iter().map(|c| c.source).find(|s| matches!(s, Source::Triangles { layer: l } if *l == Some(layer))).unwrap();
    let r = pegax_io::routes(root.as_ref()).unwrap().remove(0);
    let jump = pegax_calc::station::Equation { at: 120.0, ahead: 500.0, decreasing: false };
    let road = pegax_calc::road::Road {
        start: 20.0,
        equations: vec![jump],
        pis: r.pis.clone(),
        pvis: r.pvis.iter().map(|p| pegax_calc::profile::Pvi { s: p.s + 20.0, ..*p }).collect(),
        ..Default::default()
    };
    let report = t.update(&Settings { ground, road: Some(road.clone()), ..Default::default() });
    let line = report.road.unwrap();
    assert!(line.problems.is_empty() && line.sections > 0, "{:?}", line.problems);

    let dir = std::env::temp_dir().join(format!("pegax-landxml-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("Kuzey yolu.XML");
    assert_eq!(pegax_project::export(&t, &path, true).unwrap().written, 14);
    let back = pegax_io::routes(&path).unwrap();
    assert_eq!((back[0].start, &back[0].equations[..]), (20.0, &[jump][..]));
    assert_eq!((back.len(), &back[0].name[..], back[0].pis.len()), (1, "Kuzey yolu", r.pis.len()));
    for (a, b) in r.pis.iter().zip(&back[0].pis) {
        assert!((a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6);
    }
    // yazılan en kesitler: her kübaj kesiti, zemin noktaları yüzeyin üstünde, tasarımın ekseni kırmızı çizgide
    let x = pegax_landxml::read(&std::fs::read(&path).unwrap()).unwrap();
    let a = &x.alignments[0];
    let design = pegax_calc::road::Design::new(&road, |_| vec![]).unwrap();
    assert_eq!(a.sections.iter().filter(|q| q.design).count(), line.sections);
    assert!(a.sections.iter().filter(|q| !q.design).count() + line.missing >= line.sections);
    let drawn = x.document();
    let mut on = 0;
    for e in drawn.entities.iter().filter(|e| drawn.name(e.layer()) == Some("Kuzey yolu_KESIT")) {
        for p in e.f().as_chunks::<4>().0 {
            if let Some(z) = t.at(p[0], p[1]).map(|q| q.z).filter(|z| z.is_finite()) {
                assert!((z - p[2]).abs() < 1e-6, "{p:?} {z}");
                on += 1;
            }
        }
    }
    assert!(on > line.sections * 3, "{on}");
    for q in a.sections.iter().filter(|q| q.design) {
        let axis = q.lines[0].iter().find(|p| p[0] == 0.0).unwrap();
        assert!((axis[1] - design.profile.z(q.s - 20.0)).abs() < 1e-9);
    }
    // dever de geri döner: yeniden alınan yolun her kesitinde aynı eğim
    let again = pegax_calc::road::Road { pis: back[0].pis.clone(), ..road.clone() };
    let again = pegax_calc::road::Design::new(&again, |_| vec![]).unwrap();
    assert!(design.banking().len() > 2 && again.banking().len() == design.banking().len());
    for i in 0..=1000 {
        let s = design.alignment.length * i as f64 / 1000.0;
        let (p, q) = (design.sides(s), again.sides(s));
        assert!((0..2).all(|k| (p[k].slope - q[k].slope).abs() < 1e-8), "{s} {p:?} {q:?}");
    }
    assert_eq!(pegax_project::export(&t, &path, false).unwrap().written, 1734);
    let again = pegax_io::read_file(&path).unwrap();
    assert_eq!(pegax_model::tessellate(&again, Default::default()).tin.unwrap().triangle_count(), 1734);
    for ext in ["dwg", "ncz"] {
        let path = dir.join(format!("a.{ext}"));
        assert!(pegax_project::export(&t, &path, false).unwrap().written > 1734);
        pegax_io::read_file(&path).unwrap();
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
