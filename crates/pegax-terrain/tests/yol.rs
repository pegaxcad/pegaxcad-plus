//! Yolun arazi grafındaki yeri, arayüze giden biçimi ve kaydı.

use pegax_calc::alignment::Problem;
use pegax_terrain::road::ROW;
use pegax_terrain::*;
use std::path::{Path, PathBuf};

fn open() -> (Terrain, serde_json::Value) {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Ucgen_Model.NCZ");
    let doc = pegax_io::read_file(&path).unwrap();
    let t = Terrain::new(&doc, &mut pegax_model::tessellate(&doc, Default::default()));
    let ground = serde_json::to_value(t.choices().iter().find(|c| matches!(c.source, Source::Triangles { .. })).unwrap().source).unwrap();
    let s = serde_json::json!({ "ground": ground });
    t.update(&parse(&s));
    // yüzeyin içinde kalan üç some noktası: ortaya yakın kotlu yerler
    let b = t.overlay().bounds;
    let at = |fx: f64, fy: f64| [b.min[0] + (b.max[0] - b.min[0]) * fx, b.min[1] + (b.max[1] - b.min[1]) * fy];
    let inside = |p: [f64; 2]| t.at(p[0], p[1]).is_some();
    let mut best: Option<(f64, [[f64; 2]; 2])> = None;
    for k in 0..400 {
        let (p, q) = (at((k % 20) as f64 / 20.0, (k / 20) as f64 / 20.0), at(0.5, 0.5));
        let line = (0..=40).all(|i| inside([p[0] + (q[0] - p[0]) * i as f64 / 40.0, p[1] + (q[1] - p[1]) * i as f64 / 40.0]));
        let l = (q[0] - p[0]).hypot(q[1] - p[1]);
        if line && best.is_none_or(|b| l > b.0) {
            best = Some((l, [p, q]));
        }
    }
    let [p, q] = best.unwrap().1;
    let mut s = s;
    s["road"] = serde_json::json!({ "pis": [{ "x": p[0], "y": p[1] }, { "x": q[0], "y": q[1] }], "class": "4", "topo": "mountain" });
    (t, s)
}
fn parse(s: &serde_json::Value) -> Settings {
    serde_json::from_value(s.clone()).unwrap()
}
fn arrays(bytes: &[u8]) -> Vec<Vec<f64>> {
    let mut v = bytes.chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap()));
    let mut out = vec![];
    while let Some(n) = v.next() {
        out.push(v.by_ref().take(n as usize).collect::<Vec<_>>());
        assert_eq!(out.last().unwrap().len(), n as usize);
    }
    out
}

#[test]
fn road_follows_the_ground_and_only_its_own_part_changes() {
    let (t, mut s) = open();
    let r = t.update(&parse(&s));
    assert!(r.road_changed && !r.overlay_changed);
    let road = r.road.unwrap();
    assert!(road.problems.is_empty() && road.length > 20.0 && road.sections > 2, "{road:?}");
    // önerilen kırmızı çizgi iki uçta zemindedir
    let first = s.clone();
    let pi = |i: usize| (first["road"]["pis"][i]["x"].as_f64().unwrap(), first["road"]["pis"][i]["y"].as_f64().unwrap());
    for (v, p) in road.pvis.iter().zip([pi(0), pi(1)]) {
        assert!((v.z - t.at(p.0, p.1).unwrap().z).abs() < 0.0051, "{v:?}");
    }
    let a = arrays(&t.road());
    assert_eq!(a.len(), 17);
    // eksen noktalarının istasyonu; dever diyagramı; şevler satır satır ve şev uçları ayrı verilenlerle aynı
    assert!(a[14].len() == a[0].len() / 2 && a[14][0] == 0.0 && (a[14][a[14].len() - 1] - road.length).abs() < 1e-9);
    assert!(a[15].len() % 3 == 0 && (a[15][a[15].len() - 3] - road.length).abs() < 1e-9);
    for (r, (l, q)) in a[16].chunks(10).zip(a[3].chunks(2).zip(a[4].chunks(2))) {
        assert!((r[2] == l[0] || l[0].is_nan()) && (r[6] == q[0] || q[0].is_nan()) && (r[8] == 0.0) == l[0].is_nan());
    }
    assert_eq!(a[16].len(), road.sections * 10);
    assert!(a[11].is_empty() && a[13].is_empty());
    // görüş satırları: istasyon artar, yolun sonuna varır; iki yönde görülen ve gereken mesafe artıdır
    let sight: Vec<_> = a[12].chunks_exact(5).collect();
    assert!(a[12].len() % 5 == 0 && sight.len() > 1 && sight.windows(2).all(|w| w[1][0] > w[0][0]));
    assert!(sight[0][0] == 0.0 && sight[sight.len() - 1][0] <= road.length + 1e-9);
    assert!(sight.iter().all(|r| r[1..].iter().all(|v| *v > 0.0)));
    assert_eq!(a[8].len(), road.sections * ROW);
    assert!((a[8][a[8].len() - ROW + 7] - road.balance).abs() < 1e-9);
    assert!((a[8].chunks(ROW).map(|r| r[5]).sum::<f64>() - road.cut).abs() < 1e-6);
    assert!(a[5].len() == a[6].len() && a[6].len() == a[7].len() && a[5].windows(2).all(|w| w[1] >= w[0]));
    // sol kenar ve şev ucu yürüyüş yönünün solunda, öteki sağında
    let u = [pi(1).0 - pi(0).0, pi(1).1 - pi(0).1];
    let left = |p: &[f64]| u[0] * (p[1] - pi(0).1) - u[1] * (p[0] - pi(0).0);
    for (k, sign) in [(1, 1.0), (2, -1.0), (3, 1.0), (4, -1.0)] {
        assert!(a[k].chunks(2).filter(|p| !p[0].is_nan()).all(|p| left(p) * sign > 0.0), "{k}");
    }
    assert!(a[9].is_empty() && road.cross.is_none());

    // istasyon seçmek yalnız en kesiti hesaplar
    s["road"]["station"] = (road.length / 2.0).into();
    let r = t.update(&parse(&s));
    let cross = r.road.as_ref().unwrap().cross.unwrap();
    assert!(r.road_changed && cross.cut + cross.fill >= 0.0 && (cross.s - road.length / 2.0).abs() < 1e-9);
    assert!(!arrays(&t.road())[10].is_empty());
    let mut stripped = s.clone();
    stripped["road"]["topsoil"] = 0.3.into();
    t.update(&parse(&stripped));
    let line = arrays(&t.road()).swap_remove(13);
    let known = line.chunks(2).filter(|p| p[1].is_finite()).count();
    assert!(known >= 4 && line.chunks(2).all(|p| p[0].is_finite()), "{line:?}");
    t.update(&parse(&s));
    assert!(!t.update(&parse(&s)).road_changed);
    s["quality"] = true.into();
    assert!(!t.update(&parse(&s)).road_changed);

    // zemin düzeltilince kübaj kendiliğinden değişir
    let mid = ((pi(0).0 + pi(1).0) / 2.0, (pi(0).1 + pi(1).1) / 2.0);
    let v = t.pick(Tool::SetZ, mid.0, mid.1, 1e6).unwrap();
    s["edits"] = serde_json::json!([{ "source": s["ground"], "tool": "setZ", "x": v.x, "y": v.y, "z": v.z + 20.0 }]);
    let r = t.update(&parse(&s));
    assert!(r.road_changed && r.road.unwrap().cut > road.cut + 1.0);

    s["road"]["pis"].as_array_mut().unwrap().truncate(1);
    let r = t.update(&parse(&s));
    assert_eq!(r.road.unwrap().problems, [Problem::TooShort]);
    assert!(arrays(&t.road()).iter().all(|a| a.is_empty()) && t.road_document().is_none());
    s["road"] = serde_json::Value::Null;
    let r = t.update(&parse(&s));
    assert!(r.road.is_none() && r.road_changed);
}

#[test]
fn saved_road_reads_back() {
    let (t, s) = open();
    let r = t.update(&parse(&s)).road.unwrap();
    let doc = t.road_document().unwrap();
    let axis = arrays(&t.road()).swap_remove(0);
    let dir = std::env::temp_dir().join(format!("pegax-yol-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["yol.dwg", "yol.ncz"] {
        let path = dir.join(name);
        let saved = pegax_io::save(&path, &doc).unwrap();
        assert_eq!(saved.dropped, 0, "{name}");
        let back = pegax_io::read_file(&path).unwrap();
        let drawn = pegax_model::tessellate(&back, Default::default());
        let count = |l: &str| drawn.layers.iter().find(|x| x.name.to_uppercase() == l).map_or(0, |x| x.count as usize);
        assert_eq!((count("YOL_EKSEN"), count("YOL_KENAR"), count("YOL_SOME")), (1, 2, 1), "{name}");
        assert_eq!(count("YOL_KM"), (r.length / 100.0) as usize + 1, "{name}");
        assert!(count("YOL_SEV") >= 2, "{name}");
        assert_eq!(drawn.texts[0].text, "0+000", "{name}");
        // km yazısı solda
        let n = axis.len();
        let (u, p) = ([axis[n - 2] - axis[0], axis[n - 1] - axis[1]], [drawn.texts[0].x, drawn.texts[0].y]);
        assert!(u[0] * (p[1] - axis[1]) - u[1] * (p[0] - axis[0]) > 0.0, "{name}");
        // eksen iki uçta yerinde
        let e = back.entities.iter().find(|e| back.name(e.layer()).is_some_and(|n| n.to_uppercase() == "YOL_EKSEN")).unwrap();
        let near = |x: f64, y: f64| e.f().windows(2).any(|w| (w[0] - x).abs() < 1e-3 && (w[1] - y).abs() < 1e-3);
        assert!(near(axis[0], axis[1]) && near(axis[axis.len() - 2], axis[axis.len() - 1]), "{name}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// Başlangıç km'si raporun, tablonun ve kaydın her yerinde görünür; yol ve kesitler yerinde kalır.
#[test]
fn everything_counts_from_the_start_station() {
    let (t, mut s) = open();
    s["road"]["interval"] = 10.0.into();
    s["road"]["station"] = 15.0.into();
    let a = t.update(&parse(&s)).road.unwrap();
    let old = arrays(&t.road());
    s["road"]["start"] = 2990.0.into();
    s["road"]["station"] = 3005.0.into();
    s["road"]["pvis"] = a.pvis.iter().map(|p| serde_json::json!({ "s": p.s + 2990.0, "z": p.z })).collect();
    let b = t.update(&parse(&s)).road.unwrap();
    let new = arrays(&t.road());
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6, "{a} ≠ {b}");
    near(b.cut, a.cut);
    near(b.fill, a.fill);
    assert_eq!((b.sections, b.cross.unwrap().s), (a.sections, 3005.0));
    near(b.cross.unwrap().fill, a.cross.unwrap().fill);
    for (p, q) in a.pvis.iter().zip(&b.pvis) {
        near(p.s + 2990.0, q.s);
    }
    assert_eq!(a.issues.len(), b.issues.len());
    for (p, q) in a.issues.iter().zip(&b.issues) {
        near(p.s0 + 2990.0, q.s0);
        near(p.s1 + 2990.0, q.s1);
    }
    old[5].iter().zip(&new[5]).for_each(|(p, q)| near(p + 2990.0, *q));
    for (p, q) in old[8].chunks(ROW).zip(new[8].chunks(ROW)) {
        near(p[0] + 2990.0, q[0]);
        near(p[2], q[2]);
    }
    // ilk km yazısı yolun başı değil, 10 m ilerideki 3+000'dır
    let drawn = |t: &Terrain| pegax_model::tessellate(&t.road_document().unwrap(), Default::default()).texts;
    let label = drawn(&t);
    assert_eq!(label[0].text, "3+000");
    let (x, y) = (new[0][0], new[0][1]);
    let n = new[0].len();
    let l = (new[0][n - 2] - x).hypot(new[0][n - 1] - y);
    near(((label[0].x - x) * (new[0][n - 2] - x) + (label[0].y - y) * (new[0][n - 1] - y)) / l, 10.0);
}

/// Eşitlikten sonra km yazıları ve kesitler yeni istasyonun katlarındadır; rapor kesintisiz kalır, yol değişmez.
#[test]
fn a_station_equation_renames_what_follows() {
    let (t, mut s) = open();
    s["road"]["interval"] = 10.0.into();
    let a = t.update(&parse(&s)).road.unwrap();
    s["road"]["start"] = 95.0.into();
    s["road"]["equations"] = serde_json::json!([{ "at": 108.0, "ahead": 5195.5 }]);
    let b = t.update(&parse(&s)).road.unwrap();
    assert!((a.length - b.length).abs() < 1e-12 && b.pvis[0].s == 95.0 && (b.pvis[1].s - 95.0 - a.length).abs() < 1e-9);
    let rows = arrays(&t.road()).swap_remove(8);
    let at: Vec<f64> = rows.chunks(ROW).map(|r| (r[0] * 1e6).round() / 1e6).collect();
    assert_eq!(at[..5], [95.0, 100.0, 108.0, 112.5, 122.5]);
    let drawn = pegax_model::tessellate(&t.road_document().unwrap(), Default::default()).texts;
    let text: Vec<_> = drawn.iter().map(|t| &t.text[..]).collect();
    assert_eq!((&text[..2], text[text.len() - 1]), (&["0+100", "5+200"][..], "0+108.00 = 5+195.50"));
    // yuvarlak km'ye düşen eşitlikte tek yazı kalır
    s["road"]["equations"] = serde_json::json!([{ "at": 100.0, "ahead": 5200.0 }]);
    t.update(&parse(&s));
    let drawn = pegax_model::tessellate(&t.road_document().unwrap(), Default::default()).texts;
    let text: Vec<_> = drawn.iter().map(|t| &t.text[..]).collect();
    assert_eq!((text[0], text[text.len() - 1]), ("5+300", "0+100.00 = 5+200.00"));
}

/// Sıyırma raporda, tabloda ve en kesitte aynıdır; dengeyi yalnız kazı ve dolgu kurar.
#[test]
fn topsoil_is_reported() {
    let (t, mut s) = open();
    s["road"]["station"] = 0.0.into();
    let a = t.update(&parse(&s)).road.unwrap();
    s["road"]["topsoil"] = 0.4.into();
    let b = t.update(&parse(&s)).road.unwrap();
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6 * (1.0 + b.abs()), "{a} ≠ {b}");
    assert!(a.strip == 0.0 && b.strip > 0.0);
    near(b.fill - b.cut - b.strip, a.fill - a.cut);
    near(b.balance, b.cut - b.fill);
    let rows = arrays(&t.road()).swap_remove(8);
    near(rows.chunks(ROW).map(|r| r[9]).sum(), b.strip);
    near(rows[8], b.cross.unwrap().strip);
    assert!(rows[8] > 0.0 && rows[9] == 0.0);
}

/// Üstyapı ve cep: istasyonlar yolun başlangıcına göredir; tabakaların kalınlığı toprak işini indirir.
#[test]
fn pavement_and_lane_change_are_reported() {
    let (t, mut s) = open();
    let plain = t.update(&parse(&s)).road.unwrap();
    assert!(plain.pavement.layers.is_empty() && plain.tapers.is_empty());
    s["road"]["layers"] = serde_json::json!([{ "name": "Aşınma", "thickness": 0.05, "density": 2.4 }, { "name": "Temel", "thickness": 0.25, "shoulder": true }]);
    s["road"]["widening"] = false.into();
    let a = t.update(&parse(&s)).road.unwrap();
    assert!((a.used.pavement - 0.3).abs() < 1e-12 && a.cut > plain.cut && a.fill < plain.fill);
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-6 * (1.0 + b.abs()), "{a} ≠ {b}");
    near(a.pavement.layers[0].area, 2.0 * a.used.lanes * a.length);
    near(a.pavement.layers[1].volume, 0.25 * 2.0 * (a.used.lanes + a.used.shoulder) * a.length);
    near(a.pavement.rest, 0.05 * 2.0 * a.used.shoulder * a.length);
    assert_eq!(a.pavement.layers[1].mass, None);
    let m = a.length / 2.0;
    s["road"]["start"] = 5000.0.into();
    s["road"]["laneChanges"] = serde_json::json!([{ "width": [0.0, 3.0], "s0": 5000.0 + m, "s1": 5000.0 + m + 1.0, "taper": [2.0, 1.0] }]);
    let b = t.update(&parse(&s)).road.unwrap();
    near(b.pavement.layers[0].area, a.pavement.layers[0].area + 3.0 * 2.5);
    assert_eq!(b.tapers.len(), 1);
}

/// Palye kenarları planda, DWG'de ve NCZ'de aynı yerde ve kotundadır; palyesiz yolda katman açılmaz.
#[test]
fn benches_are_drawn_and_saved() {
    let (t, mut s) = open();
    let a = t.update(&parse(&s)).road.unwrap();
    assert!(t.road_document().unwrap().layers.iter().all(|l| l.name != "YOL_PALYE"));
    s["road"]["pvis"] = a.pvis.iter().map(|p| serde_json::json!({ "s": p.s, "z": p.z + 8.0 })).collect();
    (s["road"]["fillBenchHeight"], s["road"]["fillBenchWidth"]) = (2.0.into(), 1.5.into());
    t.update(&parse(&s));
    let sent = arrays(&t.road());
    let lines: Vec<Vec<[f64; 2]>> =
        sent[11].split(|v| v.is_nan()).filter(|l| !l.is_empty()).map(|l| l.chunks(2).map(|p| [p[0], p[1]]).collect()).collect();
    assert!(lines.len() >= 8 && lines.iter().all(|l| l.len() > 1), "{}", lines.len());
    let doc = t.road_document().unwrap();
    let dir = std::env::temp_dir().join(format!("pegax-palye-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["yol.dwg", "yol.ncz"] {
        let path = dir.join(name);
        assert_eq!(pegax_io::save(&path, &doc).unwrap().dropped, 0, "{name}");
        let back = pegax_io::read_file(&path).unwrap();
        let on = |d: &pegax_model::Document| -> Vec<Vec<f64>> {
            let on = |e: &pegax_model::EntRef| d.name(e.layer()).is_some_and(|n| n.to_uppercase() == "YOL_PALYE");
            d.entities.iter().filter(on).map(|e| e.f().to_vec()).collect()
        };
        let (want, got) = (on(&doc), on(&back));
        assert_eq!((want.len(), got.len()), (lines.len(), lines.len()), "{name}");
        // her köşe, kotuyla, geri okunan çizgide art arda bulunur
        for ((w, g), l) in want.iter().zip(&got).zip(&lines) {
            let close = |p: &[f64], q: &[f64]| p.iter().zip(q).all(|(a, b)| (a - b).abs() < 1e-3);
            for p in l {
                let from = w.windows(3).find(|q| q[..2] == p[..]).unwrap();
                assert!(g.windows(3).any(|q| close(q, from)), "{name} {from:?}");
            }
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}
