//! Yazı, ölçü ve blokların çizim dışına bakan yanı (şartname Bölüm 9 ve 10): alanlar, yüzey ve arazi uzunluğu, hesap tabloları,
//! blok kütüphanesi, harita sembolleri, hazır stiller ve yazım denetimi.

use pegax_edit::Request;
use pegax_model::Kind;
use pegax_project::{Task, Work};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn data(p: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata").join(p)
}
fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pegax-not-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn edit(w: &Work, r: Value) -> Value {
    w.edit(serde_json::from_value::<Request>(r.clone()).unwrap()).unwrap_or_else(|e| panic!("{r}: {e:?}"))
}
fn note(w: &Work, job: Value) -> Value {
    edit(w, json!({"cmd": "note", "job": job}))
}
fn run(w: &Work, module: &str, job: Value) -> Result<Value, String> {
    let task: Task = serde_json::from_value(json!({"module": module, "job": job})).unwrap();
    w.run(task).map_err(|e| e.code.to_owned())
}
fn refresh(w: &Work, epsg: i32, project: &str, utility: Value) -> usize {
    let words = ["Km", "Kazı", "Dolgu", "Kazı m³", "Dolgu m³", "Kütle", "Toplam"];
    let job =
        json!({"do": "refresh", "epsg": epsg, "fields": {"PROJE_ADI": project, "TARİH": "01.02.2026"}, "utility": utility, "words": words});
    run(w, "notes", job).unwrap()["count"].as_u64().unwrap() as usize
}
fn texts(w: &Work) -> Vec<String> {
    let e = w.editor();
    let doc = e.doc();
    let ids = (0..doc.entities.len()).filter(|i| !doc.entities.get(*i).is_deleted());
    pegax_model::tessellate_some(doc, Default::default(), ids, None).texts.iter().map(|t| t.text.to_string()).collect()
}
fn has(w: &Work, s: &str) -> bool {
    texts(w).iter().any(|t| t == s)
}

/// T10.04, T10.08: `{PROJE_ADI}`, `{TARIH}`, `{KAZI}` ve kübaj tablosu hesapla yenilenir; adım açmaz.
#[test]
fn fields_and_the_earthwork_table() {
    let w = Work::open(data("yol/baglanti.dxf")).unwrap().0;
    let line = |s: &str, y: f64| json!({"op": "line", "p": [465000, 4204000.0 + y], "height": 5, "rot": 0, "text": s, "align": [0, 0]});
    note(&w, line("{PROJE_ADI} / {TARIH}", 0.0));
    note(&w, line("Kazı {KAZI} m³", 20.0));
    note(&w, json!({"op": "table", "p": [465000, 4203900], "cells": [], "height": 3, "data": {"of": "named", "name": "kubaj"}}));
    assert!(refresh(&w, 5254, "Bağlantı yolu", Value::Null) > 0);
    assert!(has(&w, "Bağlantı yolu / 01.02.2026"), "{:?}", texts(&w));
    let ground = &serde_json::to_value(w.terrain().choices()).unwrap()[0]["source"];
    let pi = |x: f64, y: f64| json!({ "x": 465_000.0 + x, "y": 4_204_000.0 + y, "r": 350.0, "ls": 90.0 });
    let mut s = json!({"ground": ground, "road": {
        "pis": [pi(0.0, 0.0), pi(620.0, 330.0), pi(1250.0, 60.0)],
        "pvis": [{"s": 0.0, "z": 943.0}, {"s": 682.0, "z": 942.0, "l": 200.0}, {"s": 1364.0, "z": 955.9}], "speed": 80.0
    }});
    let mut cuts = vec![];
    for z in [942.0, 938.0] {
        s["road"]["pvis"][1]["z"] = json!(z);
        let r = serde_json::to_value(w.terrain().update(&serde_json::from_value(s.clone()).unwrap())).unwrap();
        assert!(refresh(&w, 5254, "Bağlantı yolu", Value::Null) > 0);
        let cut = r["road"]["cut"].as_f64().unwrap();
        assert!(has(&w, &format!("Kazı {cut:.0} m³")) && has(&w, &format!("{cut:.1}")) && has(&w, "Toplam"), "{cut}");
        // değişen yokken yenilenmez
        assert_eq!(refresh(&w, 5254, "Bağlantı yolu", Value::Null), 0);
        cuts.push(cut);
    }
    assert!(cuts[1] > cuts[0]);
    // hesapla yenilenen yazı kullanıcının adımı değildir
    let mut n = 0;
    while w.editor().undo() {
        n += 1;
    }
    assert_eq!(n, 3);
}

/// T10.10: boru etiketi tasarımın çapını ve eğimini gösterir. T9.08: kot sembolü yüzeyden okur.
#[test]
fn pipes_and_levels_from_the_design() {
    let w = Work::open(data("altyapi/sebeke.dxf")).unwrap().0;
    w.terrain().update(&serde_json::from_value(json!({"ground": {"kind": "points", "layer": null}})).unwrap());
    let sewer = json!({"layer": "KANAL", "names": "KANAL_NO", "population": 2000, "perHead": 100, "area": 3, "industry": 1});
    let utility = json!({"sewer": sewer});
    refresh(&w, 5254, "", Value::Null);
    note(&w, json!({"op": "symbol", "sign": "level", "points": [[466050, 4205040]], "height": 2, "style": ""}));
    let labels = json!([{"name": "Boru", "target": "edges", "form": "Ø{cap} %{egim:2}", "height": 1}]);
    note(&w, json!({"op": "setTables", "tables": {"labels": labels}}));
    let ids: Vec<u32> = {
        let e = w.editor();
        let on = |i: &u32| e.entity(*i).is_ok_and(|x| x.layer.as_deref() == Some("KANAL") && x.kind == Kind::LwPolyline);
        (0..e.doc().entities.len() as u32).filter(on).collect()
    };
    note(&w, json!({"op": "labelAll", "style": "Boru", "ids": ids}));
    refresh(&w, 5254, "", utility.clone());
    // z = 100 − 0,02·50 − 0,005·40
    assert!(texts(&w).iter().any(|t| t.contains("98.80")), "{:?}", texts(&w));
    let r = run(&w, "utility", json!({"do": "solve", "net": "sewer", "settings": utility})).unwrap();
    let of = |p: &Value| format!("Ø{:.0} %{:.2}", p["d"].as_f64().unwrap(), p["slope"].as_f64().unwrap() / 10.0);
    let pipes: Vec<String> = r["pipes"].as_array().unwrap().iter().map(of).collect();
    // sekiz boru yedi kenardadır: kolun böldüğü kenar tek etiket alır
    let labels: Vec<String> = texts(&w).into_iter().filter(|t| t.starts_with('Ø')).collect();
    assert_eq!((pipes.len(), labels.len()), (8, 7));
    assert!(labels.iter().all(|l| pipes.contains(l)), "{labels:?} {pipes:?}");
}

/// T10.20: arazi uzunluğu = projeksiyon boyu × (elipsoit + kot) düzeltmesi. Katsayının kendisi `pegax-crs`'te bağımsız jeodezik
/// hesapla karşılaştırılır; burada kotun ve geoidin yerine ulaştığı denetlenir.
#[test]
fn ground_distance_reads_level_and_geoid() {
    let w = Work::blank().0;
    let (a, b) = ([465_000.0, 4_204_000.0], [466_000.0, 4_204_000.0]);
    let line = |z: f64| json!({"kind": "path", "closed": false, "points": [[a[0], a[1], z, 0], [b[0], b[1], z, 0]]});
    edit(&w, json!({"cmd": "add", "shapes": [line(1000.0)], "layer": "K"}));
    let labels = json!([{"name": "Arazi", "target": "line", "form": "{arazi:3}", "height": 1}]);
    note(&w, json!({"op": "setTables", "tables": {"labels": labels}}));
    note(&w, json!({"op": "labelAll", "style": "Arazi"}));
    refresh(&w, 5254, "", Value::Null);
    let c = pegax_crs::by_epsg(5254).unwrap();
    let [lat, lon] = c.inverse(465_500.0, 4_204_000.0);
    let n = pegax_geoid::undulation(lat, lon).unwrap().0;
    let want = 1000.0 * c.ground_factor(a, b, 1000.0 + n).unwrap();
    // 3° dilimde eksenden 35 km: ölçek 1 + d²/2R² ≈ 1,0000147, kot 1/(1 + h/R)
    assert!((want - 1000.0 * (1.0 - 35e3f64.powi(2) / 2.0 / 6.37e6f64.powi(2)) * (1.0 + (1000.0 + n) / 6.37e6)).abs() < 2e-3, "{want}");
    assert!(has(&w, &format!("{want:.3}")), "{want} {:?}", texts(&w));
    // sistemin dışındaki yerel koordinatta indirgeme yoktur
    let v = Work::blank().0;
    edit(&v, json!({"cmd": "add", "shapes": [{"kind": "path", "closed": false, "points": [[0, 0, 0, 0], [100, 0, 0, 0]]}], "layer": "K"}));
    note(&v, json!({"op": "setTables", "tables": {"labels": labels}}));
    note(&v, json!({"op": "labelAll", "style": "Arazi"}));
    refresh(&v, 5254, "", Value::Null);
    assert!(has(&v, "100.000"), "{:?}", texts(&v));
}

/// T9.03: çizimdeki blok klasöre yazılır, listelenir, önizlenir ve başka çizimde iç içe tanımlarıyla kullanılır.
#[test]
fn library_across_drawings() {
    let dir = temp("kitaplik");
    let w = Work::blank().0;
    let line = |x: f64| json!({"kind": "path", "closed": false, "points": [[x, 0, 0, 0], [x + 4.0, 3, 0, 0]]});
    let first = edit(&w, json!({"cmd": "add", "shapes": [line(0.0)], "layer": "IC"}))["added"].clone();
    note(&w, json!({"op": "define", "name": "IC", "base": [0, 0], "ids": first, "convert": true}));
    let inner = w.editor().doc().entities.len() as u32 - 1;
    let more = edit(&w, json!({"cmd": "add", "shapes": [line(10.0)], "layer": "DIS"}))["added"][0].clone();
    note(&w, json!({"op": "define", "name": "DIS", "base": [0, 0], "ids": [inner, more], "convert": false}));
    let file = dir.join("alt/direkler.dwg");
    run(&w, "notes", json!({"do": "store", "name": "DIS", "path": file})).unwrap();
    assert_eq!(run(&w, "notes", json!({"do": "store", "name": "DIS", "path": file})), Err("library_exists".into()));
    std::fs::write(dir.join("not.txt"), "x").unwrap();
    std::fs::write(dir.join("bozuk.dxf"), "x").unwrap();

    let v = Work::blank().0;
    let list = run(&v, "notes", json!({"do": "library", "folders": [dir, dir.join("yok")]})).unwrap();
    let names: Vec<&str> = list.as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["alt/direkler.dwg", "bozuk.dxf"]);
    assert_eq!(run(&v, "notes", json!({"do": "contents", "path": list[1]["path"]})), Err("library_file".into()));
    let c = run(&v, "notes", json!({"do": "contents", "path": list[0]["path"]})).unwrap();
    let blocks: Vec<&str> = c["blocks"].as_array().unwrap().iter().map(|b| b["name"].as_str().unwrap()).collect();
    assert!(blocks.contains(&"DIS") && blocks.contains(&"IC"), "{blocks:?}");
    assert!(c["blocks"].as_array().unwrap().iter().all(|b| !b["lines"].as_array().unwrap().is_empty()) && c["whole"].is_null());
    let request = json!({"cmd": "note", "job": {"op": "place", "name": "DIS", "seats": [{"p": [100, 50], "scale": [2, -2], "rot": 90}]}});
    let from = json!([{"file": {"path": list[0]["path"], "name": "DIS"}}]);
    let before = edit(&v, json!({"cmd": "state"}))["revision"].clone();
    run(&v, "notes", json!({"do": "place", "from": from, "request": request, "preview": true})).unwrap();
    assert_eq!(edit(&v, json!({"cmd": "state"}))["revision"], before);
    run(&v, "notes", json!({"do": "place", "from": from, "request": request})).unwrap();
    let e = v.editor();
    assert!(e.doc().block("IC").is_some() && e.doc().layer_id("DIS").is_some());
    let id = e.doc().entities.len() as u32 - 1;
    // (4,3) → aynalı ve iki kat (8,−6) → 90° (6,8)
    let far = e.outline(&[id]).into_iter().flatten().any(|p| (p[0] - 106.0).abs() < 1e-9 && (p[1] - 58.0).abs() < 1e-9);
    assert!(far, "{:?}", e.outline(&[id]));
    drop(e);
    assert_eq!(run(&v, "notes", json!({"do": "place", "request": {"cmd": "undo"}})), Err("invalid".into()));

    // blok olarak yazılmamış çizim bütünüyle tek bloktur; koordinatlıysa tabanı köşesidir
    std::fs::copy(data("kazi/saha.dxf"), dir.join("saha.dxf")).unwrap();
    let c = run(&v, "notes", json!({"do": "contents", "path": dir.join("saha.dxf")})).unwrap();
    assert_eq!(c["whole"]["name"], "SAHA");
    let request = json!({"cmd": "note", "job": {"op": "place", "name": "SAHA", "seats": [{"p": [0, 0]}]}});
    run(&v, "notes", json!({"do": "place", "from": [{"file": {"path": dir.join("saha.dxf"), "name": "SAHA"}}], "request": request}))
        .unwrap();
    let e = v.editor();
    let id = e.doc().entities.len() as u32 - 1;
    let low = e.outline(&[id]).into_iter().flatten().fold([f64::MAX; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
    assert!(low[0].abs() < 1e-6 && low[1].abs() < 1e-6, "{low:?}");
    drop(e);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// T9.10: hazır semboller çizilir; noktalar koduna göre sembol alır.
#[test]
fn map_symbols() {
    let w = Work::blank().0;
    let list = run(&w, "notes", json!({"do": "symbols"})).unwrap();
    let list = list.as_array().unwrap();
    assert!(list.len() >= 25);
    let mut codes = std::collections::BTreeSet::new();
    for s in list {
        assert!(!s["lines"].as_array().unwrap().is_empty(), "{s}");
        // bir kod tek sembolündür
        for c in s["codes"].as_array().unwrap() {
            assert!(
                codes.insert(pegax_edit::fold(c.as_str().unwrap())) || c.as_str().unwrap() != pegax_edit::fold(c.as_str().unwrap()),
                "{c}"
            );
        }
    }
    let points: Vec<Value> = (0..3).map(|k| json!({"kind": "point", "p": [k * 10, 0, 1]})).collect();
    let ids: Vec<u32> = serde_json::from_value(edit(&w, json!({"cmd": "add", "shapes": points, "layer": "N"}))["added"].clone()).unwrap();
    let mut code = ["ED", "ym 0.5", "?"].into_iter();
    w.editor()
        .edit(&ids, |x| {
            x.s.resize(2, None);
            x.s[1] = code.next().map(str::to_owned);
            true
        })
        .unwrap();
    let rules = json!([{"code": "ED", "block": "ELEKTRIK_DIREGI"}, {"code": "YM", "block": "YANGIN_MUSLUGU"}]);
    let from = json!([{"symbol": "ELEKTRIK_DIREGI"}, {"symbol": "YANGIN_MUSLUGU"}]);
    let request = json!({"cmd": "note", "job": {"op": "codes", "rules": rules, "scale": 1}});
    let r = run(&w, "notes", json!({"do": "place", "from": from, "request": request})).unwrap();
    assert_eq!((&r["report"]["count"], &r["report"]["left"]), (&json!(2), &json!(1)));
}

/// T10.03, T10.12, T10.17: paketin stilleri çizime gelir; aynı adlı stil istenmeden değişmez; geri alınır.
#[test]
fn styles_come_with_the_standard() {
    let w = Work::blank().0;
    let list = run(&w, "layers", json!({"do": "library", "job": {"do": "list", "folder": temp("yok")}})).unwrap();
    for p in list.as_array().unwrap() {
        let s = &p["standard"];
        let n = run(&w, "layers", json!({"do": "styles", "standard": s, "replace": true})).unwrap();
        assert!(n.as_u64().unwrap() >= 5, "{n}");
        assert_eq!(run(&w, "layers", json!({"do": "styles", "standard": s, "replace": true})).unwrap(), 0);
        // kendi stillerini tutan çizimden çıkan paket aynı stilleri taşır
        let out = run(&w, "layers", json!({"do": "extract", "name": "x"})).unwrap();
        assert_eq!(out["styles"], serde_json::to_value(w.editor().tables()).unwrap());
        edit(&w, json!({"cmd": "undo"}));
        assert!(w.editor().tables().dims.is_empty());
    }
    let mut mine = list[0]["standard"].clone();
    run(&w, "layers", json!({"do": "styles", "standard": mine})).unwrap();
    mine["styles"]["dims"][0]["digits"] = json!(5);
    assert_eq!(run(&w, "layers", json!({"do": "styles", "standard": mine})).unwrap(), 0);
    assert_eq!(run(&w, "layers", json!({"do": "styles", "standard": mine, "replace": true})).unwrap(), 1);
    assert_eq!(w.editor().tables().dims[0].digits, 5);
}

/// T10.06
#[test]
fn spelling() {
    let w = Work::blank().0;
    for (k, s) in ["Yeni yol gzergahı", "parsel sınırı PEGAX", "road boundry"].iter().enumerate() {
        note(&w, json!({"op": "line", "p": [0, k * 5], "height": 1, "rot": 0, "text": s, "align": [0, 0]}));
    }
    let search = json!({"find": "", "exact": false, "word": false, "ids": [], "visible": []});
    let wrong = |languages: Value, known: Value| -> Vec<String> {
        let r = run(&w, "notes", json!({"do": "spell", "search": search, "languages": languages, "known": known})).unwrap();
        let mut v: Vec<String> = r.as_array().unwrap().iter().map(|x| x["word"].as_str().unwrap().to_lowercase()).collect();
        v.sort();
        v
    };
    assert_eq!(wrong(json!(["tr", "en"]), json!(["pegax"])), ["boundry", "gzergahı"]);
    assert_eq!(wrong(json!(["tr", "en"]), json!([])), ["boundry", "gzergahı", "pegax"]);
    assert!(wrong(json!(["tr"]), json!([])).contains(&"road".to_owned()));
    let s = run(&w, "notes", json!({"do": "suggest", "word": "boundry", "languages": ["tr", "en"]})).unwrap();
    assert!(s.as_array().unwrap().contains(&json!("boundary")), "{s}");
}
