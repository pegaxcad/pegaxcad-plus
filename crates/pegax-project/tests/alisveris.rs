//! Veri alışverişi (Bölüm 13): bağımsız kütüphanelerin yazdığı örnekler okunur, yazılan dosyalar geri okunur.
//! Örnekler ve doğru değerler `referans/sentetik_alisveris.py`'dendir.

use pegax_model::Kind;
use pegax_project::{Task, Work};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn sample(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/alisveris").join(name)
}
fn run(w: &Work, module: &str, job: Value) -> Result<Value, (String, String)> {
    let task: Task = serde_json::from_value(json!({ "module": module, "job": job })).unwrap();
    w.run(task).map_err(|e| (e.code.to_owned(), e.detail))
}
struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("pegax-alisveris-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn truth() -> Value {
    serde_json::from_str(&std::fs::read_to_string(sample("beklenen.json")).unwrap()).unwrap()
}
type P = (String, String, [f64; 3]);
fn points(w: &Work) -> Vec<P> {
    let e = w.editor();
    let all = e.on_layers(&[]).into_iter().map(|i| e.entity(i).unwrap());
    let one = |x: pegax_model::Entity| {
        let s = |k: usize| x.s.get(k).cloned().flatten().unwrap_or_default();
        (s(0), s(1), [x.f[0], x.f[1], x.f[2]])
    };
    let mut out: Vec<P> = all.filter(|e| e.kind == Kind::Point).map(one).collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}
/// Düz kapalı çizgilerin alanları, küçükten büyüğe.
fn areas(w: &Work) -> Vec<f64> {
    let e = w.editor();
    let all: Vec<_> = e.on_layers(&[]).into_iter().filter_map(|i| pegax_edit::to_track(&e.entity(i).unwrap())).collect();
    let mut out: Vec<f64> = all.iter().filter(|t| t.closed).map(|t| t.area().abs()).collect();
    out.sort_by(f64::total_cmp);
    out
}
fn check_points(w: &Work, limit: f64, level: bool) {
    let want = truth();
    let have = points(w);
    let list = want["noktalar"].as_array().unwrap();
    assert_eq!(have.len(), list.len());
    for (h, t) in have.iter().zip(list) {
        let v = |k: usize| t[k].as_f64().unwrap();
        assert_eq!((&h.0[..], &h.1[..]), (t[0].as_str().unwrap(), t[4].as_str().unwrap()));
        assert!((h.2[0] - v(1)).hypot(h.2[1] - v(2)) < limit, "{h:?} {t}");
        assert!(!level || (h.2[2] - v(3)).abs() < limit, "{h:?} {t}");
    }
}

/// T13.01, T13.04: her biçimin örneği sağlam okunur; coğrafi olanlar 1 mm içinde TM30'a gelir.
#[test]
fn samples_of_every_format_are_read() {
    let want = truth();
    for (name, geographic) in [("ornek.kml", true), ("ornek.kmz", true), ("ornek.geojson", true), ("ornek_tm30.geojson", false)] {
        let w = Work::blank().0;
        let p = run(&w, "exchange", json!({ "do": "peek", "path": sample(name) })).unwrap();
        assert_eq!(
            (&p["points"], &p["lines"], &p["areas"], &p["epsg"], &p["geographic"]),
            (&json!(3), &json!(1), &json!(1), &json!(5254), &json!(geographic)),
            "{name}"
        );
        let r = run(&w, "exchange", json!({ "do": "import", "path": sample(name), "crs": 5254 })).unwrap();
        assert_eq!(r["lost"], 0, "{name} {r}");
        check_points(&w, 1e-3, true);
        let a = areas(&w);
        let whole = want["alan"].as_f64().unwrap();
        assert!(a.len() == 2 && (a[1] - a[0] - whole).abs() < 0.01, "{name} {a:?}");
        // üç boyutlu yol, kotlarıyla
        let e = w.editor();
        let way = e.on_layers(&[]).into_iter().map(|i| e.entity(i).unwrap()).find(|x| x.kind == Kind::Polyline).unwrap();
        for (v, t) in way.f.chunks(4).zip(want["yol"].as_array().unwrap()) {
            assert!((0..3).all(|k| (v[k] - t[k].as_f64().unwrap()).abs() < 1e-3), "{name} {v:?}");
        }
    }
    let w = Work::blank().0;
    for f in ["ornek_nokta.shp", "ornek_cizgi.shp", "ornek_alan.shp"] {
        run(&w, "exchange", json!({ "do": "import", "path": sample(f), "crs": 5254 })).unwrap();
    }
    check_points(&w, 1e-9, true);
    let a = areas(&w);
    assert!((a[1] - a[0] - want["alan"].as_f64().unwrap()).abs() < 1e-6);
    // sayı alanı da gelir
    let e = w.editor();
    let first = e.on_layers(&[]).into_iter().map(|i| e.entity(i).unwrap()).find(|x| x.kind == Kind::Point).unwrap();
    assert_eq!(first.data, [("SIRA".to_owned(), "1".to_owned())]);
    drop(e);
    // başka dilime alınır
    let w = Work::blank().0;
    run(&w, "exchange", json!({ "do": "import", "path": sample("ornek.kml"), "crs": 5253 })).unwrap();
    let c = [5253, 5254].map(|e| pegax_crs::by_epsg(e).unwrap());
    let p = points(&w)[0].2;
    let q = c[0].transform(c[1], p[0], p[1]);
    assert!((q[0] - 482_310.125).hypot(q[1] - 4_421_820.25) < 1e-3);
}

/// XLSX, NMEA ve kod sayfası 1254: nokta sihirbazından.
#[test]
fn tables_and_receiver_logs_go_through_the_wizard() {
    let import = |name: &str, extra: Value| {
        let w = Work::blank().0;
        let mut j = json!({ "do": "import", "path": sample(name), "crs": 5254, "geoid": false, "average": false, "layer": "N", "clash": "replace" });
        j.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        let r = run(&w, "survey", j).unwrap();
        (w, r)
    };
    let (w, _) = import("ornek.xlsx", json!({}));
    check_points(&w, 1e-9, true);
    // T13.07: Türkçe harfler; ondalık virgül
    let r = run(&w, "survey", json!({ "do": "read", "path": sample("turkce1254.csv") })).unwrap();
    assert_eq!(
        (&r["encoding"], &r["format"]["decimal"], &r["format"]["separator"]),
        (&json!("windows1254"), &json!("comma"), &json!("semicolon"))
    );
    let (w, _) = import("turkce1254.csv", json!({}));
    check_points(&w, 1e-9, true);
    let note = |w: &Work| {
        let e = w.editor();
        let x = e.entity(e.on_layers(&[])[0]).unwrap();
        // ilk değerler (`OZGUN`) ayrıca saklanır
        x.data.into_iter().filter(|d| d.0 != "OZGUN").collect::<Vec<_>>()
    };
    assert_eq!(note(&w), [("ACIKLAMA".to_owned(), "ĞÜŞİÖÇ ğüşıöç".to_owned())]);
    // T15.08: geoitsiz alınan kot işaretli kalır, geoitle alınan işaretsiz ve düzeltilmiştir
    let (w, r) = import("ornek.nmea", json!({}));
    assert_eq!(r["added"], 3);
    let p = points(&w);
    assert!((p[0].2[0] - 482_310.125).hypot(p[0].2[1] - 4_421_820.25) < 1e-3 && (p[0].2[2] - 1012.345 - 36.5).abs() < 1e-9, "{p:?}");
    assert!(note(&w).contains(&("KOT".to_owned(), "ELIPSOIT".to_owned())));
    let (w, _) = import("ornek.nmea", json!({ "geoid": true }));
    let g = &truth()["cografi"][0];
    let n = pegax_geoid::undulation(g[1].as_f64().unwrap(), g[0].as_f64().unwrap()).unwrap().0;
    assert!((points(&w)[0].2[2] - (1048.845 - n)).abs() < 1e-6 && note(&w).iter().all(|d| d.0 != "KOT"));
}

/// T13.02: sağa ve yukarı değerin yer değiştirdiği anlaşılır; doğru dosyada uyarı yoktur.
#[test]
fn swapped_columns_are_noticed() {
    let w = Work::blank().0;
    let read = |name: &str| run(&w, "survey", json!({ "do": "read", "path": sample(name) })).unwrap();
    assert_eq!(
        (&read("takas.csv")["swapped"], &read("turkce1254.csv")["swapped"], &read("ornek.xlsx")["swapped"]),
        (&json!(true), &json!(false), &json!(false))
    );
    let olcu = |n: &str| run(&w, "survey", json!({ "do": "read", "path": sample("../olcu").join(n) })).unwrap()["swapped"].clone();
    assert!(["noktalar.csv", "saha.csv", "gnss.csv"].iter().all(|n| olcu(n) == json!(false)));
}

/// T13.03: 100 noktalık dosyadaki bilerek yapılmış 6 hata bulunur, başka uyarı çıkmaz.
#[test]
fn planted_mistakes_are_found() {
    let d = Dir::new("denetim");
    let mut rows: Vec<Vec<String>> = (0..100)
        .map(|k| {
            let (i, j) = (k % 10, k / 10);
            let z = 1000.0 + 0.05 * i as f64 + 0.03 * j as f64;
            vec![
                format!("D{k:03}"),
                format!("{:.3}", 482_300.0 + 10.0 * i as f64),
                format!("{:.3}", 4_421_800.0 + 10.0 * j as f64),
                format!("{z:.3}"),
            ]
        })
        .collect();
    rows[12][0] = "D011".into(); // yinelenen numara
    rows[35][3] = "1009.500".into(); // kot sapması
    rows[47][1] = "".into(); // boş alan
    rows[58][2] = "44218x0".into(); // sayı değil
    rows[63][1] = "4823.300".into(); // proje alanı dışında
    rows[81][3] = "10O2.1".into(); // kotta harf
    let text: String = rows.iter().map(|r| r.join(";") + "\n").collect();
    let path = d.at("yuz.csv");
    std::fs::write(&path, text).unwrap();
    let w = Work::blank().0;
    let r = run(&w, "survey", json!({ "do": "check", "path": path, "crs": 5254, "geoid": false })).unwrap();
    assert_eq!((r["count"].as_u64(), &r["format"]["columns"]), (Some(97), &json!(["name", "east", "north", "z"])));
    let faults: Vec<(u64, &str, &str)> = r["faults"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (f["line"].as_u64().unwrap(), f["column"].as_str().unwrap(), f["text"].as_str().unwrap()))
        .collect();
    assert_eq!(faults, [(48, "east", ""), (59, "north", "44218x0"), (82, "z", "10O2.1")]);
    let names = |k: &str| r[k].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    assert_eq!((names("repeats"), names("levels"), &r["outside"]), (vec!["D011".to_owned()], vec!["D035".to_owned()], &json!(1)));
    assert!((r["repeats"][0]["spread"].as_f64().unwrap() - 10.0).abs() < 1e-9);
}

/// T6.10: numara projede tekildir; çakışma kuralları ve hedef grup tek adımdır.
#[test]
fn numbers_stay_unique() {
    let w = Work::blank().0;
    let import = |layer: &str, clash: &str, group: Option<&str>| {
        let j = json!({ "do": "import", "path": sample("ornek.xlsx"), "crs": 5254, "geoid": false, "average": false, "layer": layer, "clash": clash, "group": group });
        run(&w, "survey", j).unwrap()
    };
    let names = || points(&w).into_iter().map(|p| p.0).collect::<Vec<_>>();
    let undo = || w.edit(serde_json::from_value(json!({ "cmd": "undo" })).unwrap()).unwrap();
    import("A", "skip", Some("Ölçü"));
    {
        let g = w.editor().groups();
        assert_eq!((&g[0].name[..], g[0].ids.len()), ("Ölçü", 3));
    }
    assert_eq!(import("B", "skip", None)["skipped"], 3);
    assert_eq!(names(), ["P1", "P2", "P3"]);
    assert_eq!(import("B", "renumber", None)["renamed"], 3);
    assert_eq!(names(), ["P1", "P2", "P3", "P4", "P5", "P6"]);
    undo();
    let r = import("B", "replace", None);
    assert_eq!((&r["replaced"], names().len()), (&json!(3), 3));
    undo();
    undo();
    // nokta ve grubu birlikte geri alınır
    assert!(names().is_empty() && w.editor().groups().is_empty());
    import("A", "skip", None);
    assert_eq!(run(&w, "survey", json!({ "do": "name", "name": "P2" })).unwrap(), json!({ "taken": true, "next": "P4" }));
}

/// T13.05, T13.09: dışa aktar, geri al: nokta, çizgi ve alan aynı koordinattadır.
#[test]
fn exported_files_come_back() {
    let d = Dir::new("donus");
    let w = Work::blank().0;
    run(&w, "exchange", json!({ "do": "import", "path": sample("ornek_tm30.geojson"), "crs": 5254 })).unwrap();
    let whole = truth()["alan"].as_f64().unwrap();
    for (name, to, limit) in [
        ("a.kml", 5254, 1e-4),
        ("a.kmz", 5254, 1e-4),
        ("a.geojson", 5254, 1e-9),
        ("b.geojson", 4326, 1e-4),
        ("a.shp", 5254, 1e-9),
        ("a.dxf", 5254, 1e-9),
        ("a.dwg", 5254, 1e-9),
        ("a.ncz", 5254, 1e-9),
    ] {
        let r = run(&w, "exchange", json!({ "do": "export", "path": d.at(name), "visible": [], "crs": 5254, "to": to })).unwrap();
        assert_eq!(r["lost"], 0, "{name} {r}");
        let b = Work::blank().0;
        let files: Vec<String> =
            r["files"].as_array().map_or(vec![name.into()], |f| f.iter().map(|f| f.as_str().unwrap().into()).collect());
        for f in files {
            run(&b, "exchange", json!({ "do": "import", "path": d.at(&f), "crs": 5254 })).unwrap();
        }
        let a = areas(&b);
        assert!(a.len() == 2 && (a[1] - a[0] - whole).abs() < 0.01, "{name} {a:?}");
        if name.ends_with("dwg") || name.ends_with("dxf") || name.ends_with("ncz") {
            assert_eq!(points(&b).len(), 3, "{name}");
        } else {
            check_points(&b, limit, true);
        }
    }
    // nokta tablosu: XLSX, CSV; başka sisteme
    let format = json!({ "separator": "semicolon", "decimal": "comma", "columns": ["name", "east", "north", "z", "code"], "decimals": 4 });
    for (name, to, head) in
        [("n.xlsx", 5254, json!(["No", "Y", "X", "Kot", "Kod"])), ("n.csv", 5254, json!([])), ("o.csv", 2320, json!([]))]
    {
        let j = json!({ "do": "export", "path": d.at(name), "format": format, "crs": 5254, "to": to, "visible": [], "head": head });
        assert_eq!(run(&w, "survey", j).unwrap(), 3);
        let b = Work::blank().0;
        let j = json!({ "do": "import", "path": d.at(name), "source": to, "crs": 5254, "geoid": false, "average": false, "layer": "N" });
        run(&b, "survey", j).unwrap();
        // ED50 dönüşümü iki boyutludur: gidiş-dönüş, ötelemenin karesi / R kadar açılır
        check_points(&b, if to == 2320 { 5e-3 } else { 2e-4 }, true);
    }
    let r = run(&w, "exchange", json!({ "do": "export", "path": d.at("n.xml"), "visible": [], "crs": 5254 })).unwrap();
    assert_eq!(r["written"], 3);
    let b = Work::blank().0;
    run(&b, "exchange", json!({ "do": "import", "path": d.at("n.xml"), "crs": 5254 })).unwrap();
    check_points(&b, 1e-9, true);
}

/// Kapsam: seçilenler, grup, çitle kırpılmış.
#[test]
fn only_the_chosen_part_is_written() {
    let d = Dir::new("kapsam");
    let w = Work::blank().0;
    run(&w, "exchange", json!({ "do": "import", "path": sample("ornek_tm30.geojson"), "crs": 5254 })).unwrap();
    let export = |name: &str, scope: Value| {
        run(&w, "exchange", json!({ "do": "export", "path": d.at(name), "scope": scope, "visible": [], "crs": 5254 }))
    };
    let one = w.editor().on_layers(&[])[0];
    assert_eq!(export("bir.geojson", json!({ "kind": "ids", "ids": [one] })).unwrap()["written"], 1);
    assert_eq!(export("yok.geojson", json!({ "kind": "set", "name": "yok" })).unwrap_err().0, "exchange_empty");
    // yolun ilk 20 m'si
    let fence = json!({ "kind": "polygon", "points": [[482_290, 4_421_790, 0], [482_320, 4_421_790, 0], [482_320, 4_421_812, 0], [482_290, 4_421_812, 0]] });
    export("kirp.geojson", json!({ "kind": "fence", "fence": fence, "mode": "clip" })).unwrap();
    let v: Value = serde_json::from_str(&std::fs::read_to_string(d.at("kirp.geojson")).unwrap()).unwrap();
    let c = &v["features"][0]["geometry"]["coordinates"];
    assert!((c[1][0].as_f64().unwrap() - 482_320.0).abs() < 1e-6 && (c[1][2].as_f64().unwrap() - 1010.6).abs() < 1e-6, "{v}");
    let j = json!({ "do": "table", "path": d.at("t.xlsx"), "title": "Liste", "head": ["Ad", "Y"], "rows": [["P1", 1.5], ["P2", null]], "decimals": 3 });
    assert_eq!(run(&w, "exchange", j).unwrap(), 2);
    assert!(Path::new(&d.at("t.xlsx")).exists());
}
