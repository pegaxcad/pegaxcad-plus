//! Revizyon karşılaştırma: bilinen değişiklik listeli çiftte hepsi bulunur, fazlası bulunmaz (şartname Bölüm 12, T12.14).

use pegax_edit::Request;
use pegax_project::compare::{difference, Difference, What};
use pegax_project::{State, Task, Work};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pegax-karsilastir-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn edit(w: &Work, r: Value) -> Value {
    w.edit(serde_json::from_value::<Request>(r.clone()).unwrap()).unwrap_or_else(|e| panic!("{r}: {e:?}"))
}
fn add(w: &Work, layer: &str, shape: Value) -> u32 {
    edit(w, json!({"cmd": "add", "shapes": [shape], "layer": layer}))["added"][0].as_u64().unwrap() as u32
}
fn square(x: f64, y: f64, a: f64) -> Value {
    json!({"kind": "path", "closed": true, "points": [[x, y, 0, 0], [x + a, y, 0, 0], [x + a, y + a, 0, 0], [x, y + a, 0, 0]]})
}
fn text(x: f64, y: f64, s: &str) -> Value {
    json!({"kind": "text", "p": [x, y, 0], "height": 1, "text": s})
}
fn point(x: f64, y: f64, z: f64, name: &str) -> Value {
    json!({"kind": "point", "p": [x, y, z], "name": name})
}

/// 20×20 parsel, içlerinde ada yazısı, köşelerinde adlı nokta; hepsi aynı biçimdedir: eşleme yalnız biçime bakamaz.
fn sheet() -> (Work, BTreeMap<String, u32>) {
    let w = Work::blank().0;
    let mut ids = BTreeMap::new();
    for i in 0..20 {
        for j in 0..20 {
            let (x, y) = (500_000.0 + 25.0 * i as f64, 4_400_000.0 + 25.0 * j as f64);
            ids.insert(format!("p{i}-{j}"), add(&w, "PARSEL", square(x, y, 20.0)));
            ids.insert(format!("t{i}-{j}"), add(&w, "YAZI", text(x + 10.0, y + 10.0, &format!("{}/{}", 100 + i, j))));
            ids.insert(format!("n{i}-{j}"), add(&w, "NOKTA", point(x, y, 900.0 + i as f64, &format!("N{}", 20 * i + j))));
        }
    }
    (w, ids)
}

/// Yapılan değişiklikler ve her birinin beklenen karşılığı.
fn revise(w: &Work, id: &BTreeMap<String, u32>) -> Vec<(What, &'static str, &'static str)> {
    let mut list = vec![];
    let mut done = |what, layer, how| list.push((what, layer, how));
    add(w, "PARSEL", square(500_700.0, 4_400_000.0, 30.0));
    done(What::Added, "PARSEL", "");
    add(w, "YENI", json!({"kind": "circle", "c": [500_010.0, 4_400_010.0], "r": 3}));
    done(What::Added, "YENI", "");
    edit(w, json!({"cmd": "delete", "ids": [id["p3-3"], id["t3-3"]]}));
    done(What::Removed, "PARSEL", "");
    done(What::Removed, "YAZI", "");
    edit(w, json!({"cmd": "move", "ids": [id["p5-5"]], "d": [2.0, 1.0], "copy": false}));
    done(What::Changed, "PARSEL", "moved");
    edit(w, json!({"cmd": "vertex", "id": id["p7-7"], "index": 2, "to": [500_199.0, 4_400_198.0, 0.0]}));
    done(What::Changed, "PARSEL", "shape");
    edit(w, json!({"cmd": "props", "ids": [id["p8-1"]], "color": 1}));
    done(What::Changed, "PARSEL", "color");
    edit(w, json!({"cmd": "props", "ids": [id["p8-2"]], "layer": "ADA"}));
    done(What::Changed, "ADA", "layer");
    edit(w, json!({"cmd": "props", "ids": [id["t9-9"]], "text": "999/1"}));
    done(What::Changed, "YAZI", "text");
    // adı aynı nokta yarım kilometre öteye
    edit(w, json!({"cmd": "move", "ids": [id["n1-1"]], "d": [500.0, 500.0], "copy": false}));
    done(What::Changed, "NOKTA", "moved");
    let n = id["n2-2"];
    w.editor()
        .edit(&[n], |e| {
            pegax_edit::set_z(e, 912.5);
            true
        })
        .unwrap();
    done(What::Changed, "NOKTA", "level");
    // toleranstan küçük kayma değişiklik değildir
    edit(w, json!({"cmd": "move", "ids": [id["p12-12"]], "d": [0.00004, 0.0], "copy": false}));
    list.sort();
    list
}
fn found(d: &Difference) -> Vec<(What, String, String)> {
    let mut v: Vec<_> = d.rows.iter().map(|r| (r.what, r.layer.clone(), r.how.join("+"))).collect();
    v.sort();
    v
}
fn owned(v: Vec<(What, &str, &str)>) -> Vec<(What, String, String)> {
    v.into_iter().map(|(a, b, c)| (a, b.into(), c.into())).collect()
}

#[test]
fn every_known_change_is_found_and_nothing_else() {
    let (old, _) = sheet();
    let (new, ids) = sheet();
    let wanted = owned(revise(&new, &ids));
    let (d, _) = difference(old.editor().doc(), new.editor().doc(), 1e-4);
    assert_eq!(found(&d), wanted);
    assert_eq!(d.counts, [2, 2, 7]);
    assert_eq!(d.same, 1200 - 9);
    // toplam alan: eklenen 900 m² + daire, silinen 400, köşesi çekilen parselin farkı
    let bent = {
        let r = d.rows.iter().find(|r| r.how == ["shape"]).unwrap();
        let [a, b] = r.area.unwrap();
        assert!((a - 400.0).abs() < 1e-6 && (b - 470.0).abs() < 1e-6, "{a} {b}");
        b - a
    };
    let circle = std::f64::consts::PI * 9.0;
    assert!((d.total.area[1] - d.total.area[0] - (900.0 + circle - 400.0 + bent)).abs() < 1e-3);
    let moved = d.rows.iter().find(|r| r.layer == "PARSEL" && r.how == ["moved"]).unwrap();
    assert!((moved.shift.unwrap() - 5f64.sqrt()).abs() < 1e-6);
    let words = d.rows.iter().find_map(|r| r.text.clone()).unwrap();
    assert_eq!(words, ["109/9".to_owned(), "999/1".to_owned()]);
    // tersine bakınca eklenen silinendir
    let (back, _) = difference(new.editor().doc(), old.editor().doc(), 1e-4);
    assert_eq!(back.counts, [2, 2, 7]);
}

/// Aynı liste, dosyalardan: DWG ve DXF'e yazılıp okununca nesnelerin sırası, tutamacı ve son basamakları değişir.
#[test]
fn files_of_other_formats_give_the_same_list() {
    let dir = temp("dosya");
    let (old, _) = sheet();
    let (new, ids) = sheet();
    let wanted = owned(revise(&new, &ids));
    for (a, b) in [("dwg", "dwg"), ("dwg", "dxf")] {
        let (p, q) = (dir.join(format!("a.{a}")), dir.join(format!("b.{b}")));
        old.save(&p).unwrap();
        new.save(&q).unwrap();
        let d = pegax_project::compare::files(&p, &q, 1e-4).unwrap();
        assert_eq!(found(&d), wanted, "{a} {b}");
    }
}

/// Gerçek dosyanın kendisiyle ve yeniden yazılmışıyla farkı yoktur.
#[test]
fn a_real_drawing_equals_itself() {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata");
    for name in ["sample_AC1032.dwg", "sentetik.ncz", "yol/baglanti.dxf"] {
        let d = pegax_project::compare::files(&data.join(name), &data.join(name), 1e-4).unwrap();
        assert_eq!(d.counts, [0; 3], "{name}");
        assert!(d.same > 0);
    }
}

/// Zemini 1 m yükselen 100 × 100 m'lik alan: 10 000 m³ dolgu; proje dosyasından, ekrana gidecek veriyle.
#[test]
fn the_volume_between_revisions_is_exact() {
    let dir = temp("hacim");
    let ground = |z: f64| {
        let w = Work::blank().0;
        for i in 0..=10 {
            for j in 0..=10 {
                add(&w, "KOT", point(1000.0 + 10.0 * i as f64, 2000.0 + 10.0 * j as f64, 100.0 + z, ""));
            }
        }
        w
    };
    let state = |w: &Work| {
        let layer = w.editor().doc().layer_id("KOT").unwrap();
        let settings = json!({"ground": {"kind": "points", "layer": layer}});
        json!({"crs": 5254, "visible": [true, true], "terrainOpen": true, "terrain": settings})
    };
    let (old, new) = (ground(0.0), ground(1.0));
    let file = pegax_project::save(&dir.join("eski.pegax"), &old.origin(), serde_json::from_value::<State>(state(&old)).unwrap()).unwrap();
    let s = state(&new);
    let task = |job: Value| serde_json::from_value::<Task>(json!({"module": "compare", "job": job})).unwrap();
    let d = new.run(task(json!({"do": "compare", "path": file, "state": s}))).unwrap();
    let g = &d["ground"];
    let near = |k: &str, v: f64| assert!((g[k].as_f64().unwrap() - v).abs() < 1e-6, "{k}: {g}");
    near("fill", 10_000.0);
    near("cut", 0.0);
    near("area", 10_000.0);
    assert_eq!(d["counts"], json!([0, 0, 121]), "{d}");
    assert!(new.comparison().len() > 1000);
    new.run(task(json!({"do": "clear"}))).unwrap();
    assert!(new.comparison().is_empty());
}
