//! En kesit şablonları açık çizimde: yolun ve kanalın kesitleri, DWG paftası, ondan geri çıkarılan şablon, antet, kitaplık.

use pegax_project::{Task, Work};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const O: [f64; 2] = [465_000.0, 4_204_000.0];
fn data(p: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata").join(p)
}
fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pegax-sablon-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
fn run(w: &Work, task: Value) -> Result<Value, String> {
    let task: Task = serde_json::from_value(task).unwrap();
    w.run(task).map_err(|e| e.code.to_owned())
}
fn template(w: &Work, job: Value) -> Result<Value, String> {
    run(w, json!({ "module": "template", "job": job }))
}
fn road() -> Work {
    let w = Work::open(data("yol/baglanti.dxf")).unwrap().0;
    let ground = &serde_json::to_value(w.terrain().choices()).unwrap()[0]["source"];
    let pi = |x: f64, y: f64| json!({ "x": O[0] + x, "y": O[1] + y, "r": 350.0, "ls": 90.0 });
    let road = json!({
        "pis": [pi(0.0, 0.0), pi(620.0, 330.0), pi(1250.0, 60.0)], "pvis": [{ "s": 0.0, "z": 943.0 }, { "s": 1364.0, "z": 955.9 }],
        "speed": 80.0, "emax": 8.0, "lanes": 3.5, "shoulder": 1.0, "crossfall": 2.5, "ditchDepth": 0.0, "widening": false, "interval": 20.0,
    });
    w.terrain().update(&serde_json::from_value(json!({ "ground": ground, "road": road })).unwrap());
    w
}
fn sample() -> Value {
    let band =
        |t: &str, v: &str, h: f64| json!({ "title": t, "value": v, "height": h, "layer": format!("BANT_{}", v.trim_matches(['{', '}'])) });
    json!({
        "name": "Müşteri A", "paper": "A1", "scale": 200.0, "title": "km {KM}", "note": "Ölçek {OLCEK}", "boxes": ["DOLGU A = {DOLGU_ALANI} m²", "KAZI A = {KAZI_ALANI} m²"],
        "bands": [band("Eksen mesafesi", "{EKSEN_MESAFESI}", 11.0), band("Zemin kotu", "{ZEMIN_KOTU}", 12.5), band("Proje kotu", "{PROJE_KOTU}", 11.0)],
        "decimal": ",",
    })
}
fn words() -> Value {
    let keys = [
        "project",
        "title",
        "owner",
        "drawn",
        "checked",
        "approved",
        "date",
        "scale",
        "system",
        "sheet",
        "key",
        "north",
        "profile",
        "cross",
        "horizontal",
        "vertical",
        "station",
        "ground",
        "design",
        "formation",
        "difference",
        "grade",
        "curves",
        "offset",
        "cut",
        "fill",
        "strip",
        "systemName",
    ];
    let mut w: serde_json::Map<String, Value> = keys.iter().map(|k| (k.to_string(), json!(k))).collect();
    w.insert("decimal".into(), json!("."));
    Value::Object(w)
}
fn texts(v: &Value) -> Vec<&str> {
    v["marks"].as_array().unwrap().iter().filter_map(|m| m["text"].as_str()).collect()
}
fn preview(w: &Work, t: &Value, at: usize, utility: Option<Value>) -> Result<Value, String> {
    template(w, json!({ "do": "preview", "template": t, "settings": {}, "words": words(), "at": at, "utility": utility }))
}

#[test]
fn sections_of_the_road() {
    let w = road();
    let p = preview(&w, &sample(), 21, None).unwrap();
    assert!(p["count"].as_u64().unwrap() > 60);
    assert!(texts(&p).contains(&"km 0+420,00"));
    assert_eq!(p["bands"].as_array().unwrap().len(), 3);
    // eksendeki proje kotu, kırmızı çizginin verdiği
    let z = 943.0 + 12.9 * 420.0 / 1364.0;
    let mut t = sample();
    t["note"] = json!("{EKSEN_KOTU:0.000}");
    let p = preview(&w, &t, 21, None).unwrap();
    assert!(texts(&p).contains(&format!("{z:.3}").replace('.', ",").as_str()));
    // sıra taşarsa sonuncu
    assert!(preview(&w, &sample(), 100_000, None).is_ok());
    let mut bad = sample();
    bad["bands"][0]["format"] = json!("x");
    assert_eq!(preview(&w, &bad, 0, None), Err("invalid".into()));
}

#[test]
fn a_sheet_in_dwg_gives_its_template_back() {
    let w = road();
    let dir = temp("dwg");
    let file = dir.join("kesit.dwg");
    let plot = |path: Option<&Path>| {
        run(
            &w,
            json!({ "module": "plot", "path": path, "job": { "view": "cross", "words": words(), "settings": { "template": sample(), "project": "Bağlantı yolu" } } }),
        )
    };
    let count = plot(None).unwrap();
    let n = count["pages"].as_u64().unwrap();
    assert!(n > 1 && count["large"] == 0);
    assert_eq!(plot(Some(&file)).unwrap()["pages"], n);
    assert_eq!(plot(Some(&dir.join("kesit.pdf"))).unwrap()["pages"], n);
    assert!(std::fs::read(dir.join("kesit.pdf")).unwrap().starts_with(b"%PDF"));

    let r = template(&w, json!({ "do": "extract", "path": file })).unwrap();
    assert_eq!(r["found"], json!({ "bands": 3, "scale": true, "title": true, "boxes": true, "unknown": [] }));
    let t = &r["template"];
    let want = sample();
    for k in ["scale", "title", "boxes", "decimal"] {
        assert_eq!(t[k], want[k], "{k}");
    }
    for (a, b) in t["bands"].as_array().unwrap().iter().zip(want["bands"].as_array().unwrap()) {
        for k in ["title", "value", "height", "layer"] {
            assert_eq!(a[k], b[k], "{k}");
        }
        assert_eq!((&a["text"], &a["vertical"], &a["format"]), (&json!(2.0), &json!(true), &json!("0.00")));
    }
    // kâğıttaki 1 m, DWG'de de 1 birimdir: yazının eksene uzaklığı, yazan mesafedir
    let open = Work::open(file).unwrap().0;
    let d = open.drawing();
    let row: Vec<(f64, f64, f64)> = d
        .texts
        .iter()
        .filter(|t| d.layers[t.layer as usize].name == "BANT_EKSEN_MESAFESI")
        .map(|t| (t.y, t.x, t.text.replace(',', ".").parse().unwrap()))
        .collect();
    let axes: Vec<_> = row.iter().filter(|t| t.2 == 0.0).collect();
    assert!(axes.len() as u64 > 60);
    for t in &row {
        assert!(axes.iter().any(|a| (t.0 - a.0).abs() < 1e-6 && (t.1 - a.1 - t.2).abs() < 0.0051), "{t:?}");
    }
    // çizelgesi olmayan çizimden şablon çıkmaz
    assert_eq!(template(&w, json!({ "do": "extract", "path": data("yol/baglanti.dxf") })), Err("template_no_bands".into()));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn title_block_from_a_drawing() {
    let w = Work::blank().0;
    let dir = temp("antet");
    let file = dir.join("antet.dxf");
    let line = |a: [f64; 2], b: [f64; 2]| format!("0\nLINE\n8\n0\n10\n{}\n20\n{}\n11\n{}\n21\n{}\n", a[0], a[1], b[0], b[1]);
    let mut s = "0\nSECTION\n2\nENTITIES\n".to_string();
    for (a, b) in [([10.0, 5.0], [28.0, 5.0]), ([28.0, 5.0], [28.0, 8.0]), ([28.0, 8.0], [10.0, 8.0]), ([10.0, 8.0], [10.0, 5.0])] {
        s += &line(a, b);
    }
    s += "0\nTEXT\n8\n0\n10\n11.0\n20\n6.0\n40\n0.3\n1\nPafta {PAFTA_NO}\n0\nENDSEC\n0\nEOF\n";
    std::fs::write(&file, s).unwrap();
    // santimetre çizilmiş antet
    let b = template(&w, json!({ "do": "title", "path": file, "unit": 10.0 })).unwrap();
    assert_eq!(b["size"], json!([180.0, 30.0]));
    assert_eq!(b["lines"], json!([[[0.0, 0.0], [180.0, 0.0], [180.0, 30.0], [0.0, 30.0], [0.0, 0.0]]]));
    assert_eq!(b["texts"], json!([[[10.0, 10.0], "Pafta {PAFTA_NO}", 3.0, 0.0]]));
    let mut t = sample();
    t["block"] = b;
    let p = preview(&road(), &t, 0, None).unwrap();
    assert!(texts(&p).contains(&"Pafta {PAFTA_NO}"));
    assert_eq!(template(&w, json!({ "do": "title", "path": file, "unit": 1000.0 })), Err("template_title_size".into()));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn library_keeps_versions_and_names() {
    let w = Work::blank().0;
    let folder = temp("kitaplik");
    let store = |t: &Value, group: &str, was: Value| {
        template(&w, json!({ "do": "store", "folder": folder, "group": group, "template": t, "was": was }))
    };
    let list = || template(&w, json!({ "do": "list", "folder": folder })).unwrap();
    assert_eq!(list(), json!([]));
    let mut t = sample();
    t["name"] = json!("A/B: \"yol\"");
    let t = store(&t, "client", Value::Null).unwrap();
    assert_eq!(t["version"], 1);
    // aynı adla yeni şablon eskisini ezmez, kendisi yeni sürüm olur
    assert_eq!(store(&t, "client", Value::Null), Err("template_exists".into()));
    let t = store(&t, "client", json!(["client", t["name"]])).unwrap();
    assert_eq!(t["version"], 2);
    // ad ve bölüm değişince eski dosya kalmaz
    let mut u = t.clone();
    u["name"] = json!("PEGA standart");
    let u = store(&u, "company", json!(["client", t["name"]])).unwrap();
    assert_eq!(list(), json!([{ "group": "company", "template": u }]));
    let file = folder.join("dis.pegaxkesit");
    template(&w, json!({ "do": "write", "path": file, "template": u })).unwrap();
    assert_eq!(template(&w, json!({ "do": "read", "path": file })).unwrap(), u);
    std::fs::write(&file, "{}").unwrap();
    assert_eq!(template(&w, json!({ "do": "read", "path": file })), Err("template_file".into()));
    assert!(template(&w, json!({ "do": "write", "path": folder.join("x.dwg"), "template": u })).is_err());
    template(&w, json!({ "do": "remove", "folder": folder, "group": "company", "name": "PEGA standart" })).unwrap();
    assert_eq!(list(), json!([]));
    assert_eq!(store(&json!({ "name": " " }), "client", Value::Null), Err("template_name".into()));
    std::fs::remove_dir_all(folder).unwrap();
}

/// Kanal: hendek alanı, metrajdaki kesit alanıyla aynıdır (taban genişliği × derinlik, düz zeminde).
#[test]
fn trenches_of_the_sewer() {
    let w = Work::open(data("altyapi/atiksu.dxf")).unwrap().0;
    let choices = serde_json::to_value(w.terrain().choices()).unwrap();
    let ground = &choices.as_array().unwrap().iter().find(|c| c.to_string().contains("ZEMIN")).unwrap()["source"];
    w.terrain().update(&serde_json::from_value(json!({ "ground": ground })).unwrap());
    let sewer = json!({
        "layer": "ATIKSU", "names": "BACA_NO", "sizes": "300", "cover": 1.5, "speed": [0.5, 3.0], "depth": 5.0, "slopes": [5.0, 200.0], "along": 4.0, "outer": 1.13, "drop": 0.02,
        "nodes": [{ "at": [O[0] + 20.0, O[1] + 40.0], "load": 5.0 }],
    });
    let mut t = sample();
    t["kind"] = json!("sewer");
    t["boxes"] = json!([
        "{HAT}",
        "Ø{CAP:0}",
        "{HENDEK_DERINLIGI:0.000}",
        "{HENDEK_GENISLIGI:0.000}",
        "{KAZI_ALANI:0.0000}",
        "{AKAR_KOTU:0.000}",
        "{KUM_ALANI:0.0000}"
    ]);
    let p = preview(&w, &t, 0, Some(json!({ "sewer": sewer }))).unwrap();
    // 447 m, 20 m'de bir ve her borunun başında: her boruda 4
    assert_eq!(p["count"], 24);
    let v = texts(&p);
    let at = v.iter().position(|s| *s == "B1–B2").unwrap();
    let num = |i: usize| v[at + i].replace(',', ".").parse::<f64>().unwrap();
    assert_eq!(v[at + 1], "Ø300");
    let (depth, wide, cut) = (num(2), num(3), num(4));
    assert!((wide - (0.339 + 0.6)).abs() < 1e-3 && (depth - 1.92).abs() < 0.03, "{depth} {wide}");
    assert!((cut - depth * wide).abs() < 0.01, "{cut}");
    // kum: 10 cm altta, 30 cm üstte, boru düşülmüş
    let sand = wide * (0.1 + 0.339 + 0.3) - std::f64::consts::PI * 0.339 * 0.339 / 4.0;
    assert!((num(6) - sand).abs() < 1e-3);
    assert_eq!(p["sample"], false);
    // şebeke yokken düzenleyici örnek hendeği gösterir, pafta yazılmaz
    let p = preview(&w, &t, 0, None).unwrap();
    assert_eq!((&p["sample"], &p["count"]), (&json!(true), &json!(1)));
    let job = json!({ "view": "cross", "words": words(), "settings": { "template": t } });
    assert_eq!(run(&w, json!({ "module": "plot", "path": null, "job": job })), Err("template_no_sewer".into()));
}
