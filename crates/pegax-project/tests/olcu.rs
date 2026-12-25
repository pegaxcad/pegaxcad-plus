//! Ölçü modülü: dosyadan çizime, çizimden dosyaya, defterden dengelenmiş noktalara.

use pegax_edit::Request;
use pegax_project::{Task, Work};
use serde_json::{json, Value};
use std::path::PathBuf;

fn sample(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/olcu").join(name)
}
fn run(w: &Work, job: Value) -> Result<Value, (String, String)> {
    let task: Task = serde_json::from_value(json!({ "module": "survey", "job": job })).unwrap();
    w.run(task).map_err(|e| (e.code.to_owned(), e.detail))
}
fn count(w: &Work) -> usize {
    let e = w.editor();
    e.on_layers(&[]).len()
}

#[test]
fn list_goes_into_the_drawing_and_out() {
    let w = Work::blank().0;
    let path = sample("noktalar.csv");
    let r = run(&w, json!({ "do": "read", "path": path })).unwrap();
    assert_eq!((&r["count"], &r["bad"], &r["format"]["columns"]), (&json!(4), &json!([5]), &json!(["name", "north", "east", "z", "code"])));
    assert_eq!((&r["repeats"][0]["name"], &r["rows"][0][4]), (&json!("N1"), &json!("ağaç")));
    let import = |average: bool| json!({ "do": "import", "path": path, "crs": 5254, "geoid": true, "average": average, "layer": "NOKTA" });
    assert_eq!(run(&w, import(true)).unwrap(), json!({ "added": 3, "replaced": 0, "missing": 0, "skipped": 0, "renamed": 0 }));
    // yeniden alınan liste eskisinin yerine geçer; tek adımda geri alınır
    assert_eq!(run(&w, import(false)).unwrap(), json!({ "added": 4, "replaced": 3, "missing": 0, "skipped": 0, "renamed": 0 }));
    assert_eq!(count(&w), 4);
    w.edit(serde_json::from_value::<Request>(json!({ "cmd": "undo" })).unwrap()).unwrap();
    assert_eq!(count(&w), 3);

    let out = std::env::temp_dir().join(format!("pegax-olcu-{}.csv", std::process::id()));
    let format =
        json!({ "separator": "semicolon", "columns": ["name", "east", "north", "z", "lat", "lon", "height", "code"], "decimals": 3 });
    let export = |visible: Value| json!({ "do": "export", "path": out, "format": format, "crs": 5254, "visible": visible });
    assert_eq!(run(&w, export(json!([]))).unwrap(), json!(3));
    let text = std::fs::read_to_string(&out).unwrap();
    let rows: Vec<Vec<&str>> = text.trim_start_matches('\u{feff}').lines().map(|l| l.split(';').collect()).collect();
    assert_eq!((&rows[0][..4], rows[0][7], rows[2][3]), (&["N1", "465200.090", "4204100.260", "101.220"][..], "ağaç", ""));
    // elipsoit yüksekliği = kot + geoit
    let n = pegax_geoid::undulation(rows[0][4].parse().unwrap(), rows[0][5].parse().unwrap()).unwrap().0;
    assert!((rows[0][6].parse::<f64>().unwrap() - 101.22 - n).abs() < 2e-3);
    assert_eq!(run(&w, export(json!([false, false]))).unwrap_err().0, "survey_points");
    std::fs::remove_file(out).unwrap();
}

#[test]
fn gnss_list_is_projected() {
    let w = Work::blank().0;
    let r = run(&w, json!({ "do": "import", "path": sample("gnss.csv"), "crs": 5254, "geoid": true, "average": true, "layer": "GNSS" }))
        .unwrap();
    assert_eq!(r, json!({ "added": 2, "replaced": 0, "missing": 0, "skipped": 0, "renamed": 0 }));
    let e = w.editor();
    let f = e.entity(0).unwrap().f;
    let want = pegax_crs::by_epsg(5254).unwrap().forward(37.95, 29.98);
    let n = pegax_geoid::undulation(37.95, 29.98).unwrap().0;
    assert_eq!(f, [want[0], want[1], 900.123 - n]);
}

fn settings() -> Value {
    let w = Work::blank().0;
    let r = run(&w, json!({ "do": "read", "path": sample("poligon.gsi") })).unwrap();
    assert_eq!(r["book"][1], "gon");
    let text = "K E 465905 4204220 130\n".to_owned() + r["book"][0].as_str().unwrap();
    json!({ "book": text, "angle": "gon", "route": "A P1 P2 P3 C", "back": "B", "ahead": "E" })
}

#[test]
fn field_book_is_adjusted_and_drawn() {
    let w = Work::blank().0;
    let mut s = settings();
    // bilinen B noktası çizimden gelir
    let point = json!({ "cmd": "add", "layer": "NIRENGI", "color": null, "shapes": [{ "kind": "point", "p": [465310.5, 4204120.25, 112.5], "name": "B", "code": "" }] });
    w.edit(serde_json::from_value(point).unwrap()).unwrap();
    let k = run(&w, json!({ "do": "known", "settings": s, "visible": [] })).unwrap();
    assert_eq!(k["count"], 1);
    s["book"] = json!(k["text"].as_str().unwrap().to_owned() + s["book"].as_str().unwrap());
    let r = run(&w, json!({ "do": "solve", "settings": s })).unwrap();
    assert_eq!((r["points"].as_array().unwrap().len(), &r["missing"], &r["bad"]), (8, &json!([]), &json!([])));
    let t = run(&w, json!({ "do": "traverse", "settings": s })).unwrap();
    assert!(t["angle"]["ok"] == true && t["across"]["ok"] == true && t["along"]["ok"] == true && t["height"]["ok"] == true, "{t}");
    // çizimdeki B yinelenmez
    let draw = |route: bool| json!({ "do": "draw", "settings": s, "layer": "OLCU", "route": route });
    assert_eq!(run(&w, draw(false)).unwrap(), json!({ "added": 7, "replaced": 0, "missing": 0 }));
    // yeniden hesap: hesaplananların yerini alır; bilinenler artık çizimdedir
    assert_eq!(run(&w, draw(false)).unwrap(), json!({ "added": 4, "replaced": 4, "missing": 0 }));
    assert_eq!(run(&w, draw(true)).unwrap(), json!({ "added": 3, "replaced": 3, "missing": 0 }));
    let ppm = run(&w, json!({ "do": "scale", "settings": s, "crs": 5254 })).unwrap().as_f64().unwrap();
    assert!((-40.0..0.0).contains(&ppm), "{ppm}");

    let code = |s: Value, job: &str| run(&w, json!({ "do": job, "settings": s })).unwrap_err();
    assert_eq!(code(json!({}), "solve").0, "survey_known");
    assert_eq!(code(json!({ "direction": 0.0 }), "solve").0, "invalid");
    assert_eq!(code(json!({ "book": "K A 1 2\nK B 5 6\n", "route": "A P", "back": "B" }), "traverse"), ("survey_angle".into(), "A".into()));
}

#[test]
fn drawing_moves_with_the_fitted_transform() {
    let w = Work::blank().0;
    run(&w, json!({ "do": "import", "path": sample("noktalar.csv"), "crs": 5254, "geoid": false, "average": true, "layer": "N" })).unwrap();
    // 90° (100 gon) dönüklük ve öteleme
    let s = json!({ "pairs": "a 465200 4204100 1000 2000\nb 465300 4204100 1000 1900\n" });
    let f = run(&w, json!({ "do": "fit", "settings": s })).unwrap();
    assert!((f["fit"]["turn"].as_f64().unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-9 && f["fit"]["s0"].is_null());
    assert_eq!(run(&w, json!({ "do": "apply", "settings": s, "visible": [] })).unwrap()["added"], 3);
    let e = w.editor();
    let p = e.entity(3).unwrap().f;
    assert!((p[0] - 1000.26).abs() < 1e-6 && (p[1] - 1999.91).abs() < 1e-6, "{p:?}");
}

#[test]
fn reports_are_only_text() {
    let w = Work::blank().0;
    let write = |name: &str| {
        let path = std::env::temp_dir().join(format!("pegax-{}-{name}", std::process::id()));
        (w.run(serde_json::from_value(json!({ "module": "write", "path": path, "text": "a;ğ\r\n" })).unwrap()), path)
    };
    let (r, path) = write("rapor.csv");
    r.unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), "\u{feff}a;ğ\r\n".as_bytes());
    std::fs::remove_file(path).unwrap();
    assert_eq!(write("x.bat").0.unwrap_err().code, "save_io");
}

/// İçe aktarma sihirbazının denetimi, `referans/sentetik_gnss.py` ile.
#[test]
fn list_is_checked_before_it_is_taken() {
    let w = Work::blank().0;
    let format = json!({ "separator": "comma", "columns": ["name", "lat", "lon", "height", "code"], "skip": 0, "decimals": 3 });
    let check = json!({ "do": "check", "path": sample("saha.csv"), "format": format, "source": null, "crs": 5254, "geoid": true });
    let r = run(&w, check).unwrap();
    assert_eq!((&r["count"], &r["bad"], &r["missing"], &r["outside"]), (&json!(1284), &json!([]), &json!(0), &json!(0)));
    assert_eq!((r["repeats"].as_array().unwrap().len(), &r["repeats"][0]["name"]), (1, &json!("P0457")));
    // 1e-7° enlem 11,1 mm, 1e-7° boylam 8,8 mm: 14,2 mm
    assert!((r["repeats"][0]["spread"].as_f64().unwrap() - 0.0142).abs() < 2e-4);
    let odd = r["levels"].as_array().unwrap();
    assert_eq!((odd.len(), &odd[0]["name"]), (1, &json!("P1102")));
    assert!((odd[0]["dz"].as_f64().unwrap() + 14.0).abs() < 0.3);
    // uyarılı satırlar ve komşuları; önizleme elli satıra tamamlanır
    assert_eq!(r["rows"].as_array().unwrap().len(), 50);
    let states: Vec<_> = r["rows"].as_array().unwrap().iter().filter(|r| r["state"] != "good").map(|r| r["name"].clone()).collect();
    assert_eq!(states, [json!("P0457"), json!("P0457"), json!("P1102")]);
    let import = |merge: Value, skip: Value| {
        json!({ "do": "import", "path": sample("saha.csv"), "format": format, "crs": 5254, "geoid": true, "average": false, "layer": "GNSS",
                "merge": merge, "skip": skip })
    };
    assert_eq!(run(&w, import(json!(["P0457"]), json!([odd[0]["index"]]))).unwrap()["added"], 1282);
    assert_eq!(run(&w, import(json!([]), json!([]))).unwrap()["added"], 1284);

    // başka sistemdeki liste çizimin sistemine çevrilir; yanlış sistem seçilirse noktalar dışarıda kalır
    let other = Work::blank().0;
    let r = json!({ "do": "import", "path": sample("noktalar.csv"), "crs": 5255, "source": 5254, "geoid": false, "average": true, "layer": "N" });
    run(&other, r).unwrap();
    let f = other.editor().entity(0).unwrap().f;
    let crs = |e| pegax_crs::by_epsg(e).unwrap();
    let back = crs(5255).transform(crs(5254), f[0], f[1]);
    assert!((back[0] - 465_200.09).abs() < 2e-3 && (back[1] - 4_204_100.26).abs() < 2e-3, "{back:?}");
    let r = json!({ "do": "check", "path": sample("saha.csv"), "format": format, "source": null, "crs": 5259, "geoid": true });
    assert_eq!(run(&w, r).unwrap()["outside"], 1284);
}
