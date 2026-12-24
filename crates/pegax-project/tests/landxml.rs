//! Açık LandXML çizimin yüzeyini ve yolunu LandXML, DWG ve NCZ olarak kaydetme.

use pegax_terrain::{Settings, Source, Terrain};

#[test]
fn save_surface_and_road() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/sentetik.xml");
    let doc = pegax_io::read_file(root.as_ref()).unwrap();
    let mut d = pegax_model::tessellate(&doc, Default::default());
    let layer = d.layers.iter().position(|l| l.name.starts_with("Arazi")).unwrap() as u32;
    let t = Terrain::new(&doc, &mut d);
    let names: Vec<_> = t.choices().iter().take(4).map(|c| &c.layer[..]).collect();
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
    let report = t.update(&Settings { ground, road: Some(road), ..Default::default() });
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
