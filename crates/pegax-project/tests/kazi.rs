//! Kazı modülü: çizimden toplu alım, aşamalı hesap, denge, ara alım, çıktılar. Sayılar `tasarim/v3/referans/kazi`'dendir.

use pegax_edit::{path, text};
use pegax_model::{Entity, Kind};
use pegax_project::{Task, TaskError, Work};
use serde_json::{json, Value};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tasarim/v3/referans/kazi/");
fn file(n: &str) -> String {
    std::fs::read_to_string(format!("{DIR}{n}")).unwrap()
}
fn read(n: &str) -> Value {
    serde_json::from_str(&file(n)).unwrap()
}
fn run(w: &Work, mut j: Value) -> Result<Value, TaskError> {
    let o = j.as_object_mut().unwrap();
    let job = json!(o.clone());
    let t: Task = serde_json::from_value(json!({ "module": "dig", "job": job })).unwrap();
    w.run(t)
}
fn near(a: &Value, b: f64, by: f64, what: &str) {
    let a = a.as_f64().unwrap_or_else(|| panic!("{what}: {a}"));
    assert!((a - b).abs() <= by, "{what}: {a} beklenen {b}");
}
fn ring(v: &Value) -> Vec<[f64; 4]> {
    let v: Vec<[f64; 2]> = serde_json::from_value(v.clone()).unwrap();
    v.iter().map(|p| [p[0], p[1], 0.0, 0.0]).collect()
}
fn layer(w: &Work) -> Value {
    json!(w.current_terrain().choices().iter().find(|c| c.layer == "ZEMIN").unwrap().source)["layer"].clone()
}
/// Referanstaki zemin ve temeller; A'nın kotu iki kez aynı, `EKSIK` kotsuz, `CIFT` iki ayrı kotlu.
fn work() -> (Work, Value) {
    let input = read("girdi.json");
    let mut list = vec![];
    let mut put = |mut e: Entity, layer: &str| {
        e.layer = Some(layer.into());
        list.push(e);
    };
    for l in file("zemin.txt").lines() {
        let v: Vec<f64> = l.split_whitespace().map(|v| v.parse().unwrap()).collect();
        put(Entity::new(Kind::Point, v, vec![]), "ZEMIN");
    }
    let mut block = |name: &str, r: Vec<[f64; 4]>, levels: &[f64]| {
        let c = r.iter().fold([0.0; 2], |s, p| [s[0] + p[0] / r.len() as f64, s[1] + p[1] / r.len() as f64]);
        put(path(&r, true).unwrap(), "TEMEL_ALAN");
        put(text([c[0], c[1], 0.0], 0.5, 0.0, name, [1, 2]), "YAZI");
        for (i, z) in levels.iter().enumerate() {
            put(text([c[0], c[1] - 1.0 - i as f64, 0.0], 0.5, 0.0, &format!("KK: {z:.2}"), [1, 2]), "YAZI");
        }
    };
    for (name, v) in input["temeller"].as_object().unwrap() {
        let z = v["taban_kotu"].as_f64().unwrap();
        block(name, ring(&v["cizgi"]), &vec![z; if name.contains('A') { 2 } else { 1 }]);
    }
    let small = |x: f64| [[x, 300.0], [x + 9.0, 300.0], [x + 9.0, 309.0], [x, 309.0]].map(|p| [p[0], p[1], 0.0, 0.0]).to_vec();
    block("EKSIK", small(0.0), &[]);
    block("CIFT", small(20.0), &[1.0, 2.0]);
    put(path(&[[5.0, 5.0, 0.0, 0.0], [45.0, 5.0, 0.0, 0.0]], false).unwrap(), "BORU");
    let w = Work::blank().0;
    w.editor().commit(vec![], &list).unwrap();
    let s = serde_json::from_value(json!({ "ground": { "kind": "points", "layer": layer(&w) } })).unwrap();
    assert!(w.update_terrain(&s).surface.is_some());
    (w, input)
}

#[test]
fn from_the_drawing_to_the_table() {
    let (w, input) = work();
    let want = read("beklenen.json");
    let r = run(&w, json!({ "do": "collect", "layer": "TEMEL_ALAN", "prefix": "KK" })).unwrap();
    let areas = r["areas"].as_array().unwrap();
    assert_eq!((areas.len(), &r["repeated"]), (8, &json!(1)));
    let of = |n: &str| areas.iter().find(|a| a["name"] == n).unwrap_or_else(|| panic!("{n}: {r}"));
    assert_eq!((&of("EKSIK")["level"], &of("EKSIK")["levels"]), (&json!(null), &json!([])));
    assert_eq!((&of("CIFT")["level"], &of("CIFT")["levels"]), (&json!(null), &json!([1.0, 2.0])));

    let known = areas.iter().filter(|a| !a["level"].is_null());
    let pits: Vec<Value> =
        known.map(|a| json!({ "name": a["name"], "ring": a["ring"], "level": a["level"], "gap": 0.5, "slope": 0.5 })).collect();
    let pads: Vec<Value> = input["platformlar"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(n, v)| json!({ "name": n, "kind": "platform", "ring": v["cizgi"], "level": v["kot"], "slope": 1.0, "fillSlope": 1.5 }))
        .collect();
    let mut s = json!({
        "stages": [{ "name": "1", "areas": pads }, { "name": "2", "areas": pits }, { "name": "3", "backfill": true }],
        "parcel": { "name": "", "ring": input["parsel"] }, "soils": [{ "name": "toprak", "to": 2.0, "swell": 1.2 }, { "name": "kaya", "to": null, "swell": 1.5 }],
    });
    let solve = |s: &Value| run(&w, json!({ "do": "solve", "settings": s }));
    let r = solve(&s).unwrap();
    let n = |k: &str| want[k].as_f64().unwrap();
    let close = |a: &Value, k: &str| near(a, n(k), 0.002 * n(k), k);
    close(&r["stages"][0]["cut"], "terasman_kazi");
    close(&r["stages"][0]["fill"], "terasman_dolgu");
    close(&r["stages"][1]["cut"], "temel_birlesik");
    close(&r["stages"][2]["fill"], "geri_dolgu");
    let soils: f64 = r["stages"][1]["soils"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).sum();
    near(&json!(soils), r["stages"][1]["cut"].as_f64().unwrap(), 1e-6, "sınıflar");
    // sahanın hesabı `site`'ın tek alanınkiyle de uyuşur: kesitte taban kotu
    let rows = r["section"]["rows"].as_array().unwrap();
    assert_eq!((rows.len(), rows[0].as_array().unwrap().len()), (601, 5));

    // kot değişince cetvel, plan ve kesit birlikte
    let mut t = s.clone();
    let z = t["stages"][1]["areas"][0]["level"].as_f64().unwrap() - 1.0;
    t["stages"][1]["areas"][0]["level"] = json!(z);
    let q = solve(&t).unwrap();
    assert!(q["stages"][1]["cut"].as_f64().unwrap() > r["stages"][1]["cut"].as_f64().unwrap() + 100.0);
    assert!(
        q["new"][1] != r["new"][1]
            && q["new"][0] == r["new"][0]
            && q["stages"][1]["parts"][0]["mouth"] != r["stages"][1]["parts"][0]["mouth"]
    );

    // kotsuz alan hesaba girmez, adıyla söylenir
    t["stages"][1]["areas"][0]["level"] = Value::Null;
    let e = solve(&t).unwrap_err();
    assert_eq!((e.code, &e.detail[..]), ("dig_invalid", pits[0]["name"].as_str().unwrap()));

    // denge: dönen farkla kazı dolguya eşit
    let by = run(&w, json!({ "do": "balance", "settings": s, "stage": 0 })).unwrap()["by"].as_f64().unwrap();
    let mut t = s.clone();
    for a in t["stages"][0]["areas"].as_array_mut().unwrap() {
        a["level"] = json!(a["level"].as_f64().unwrap() + by);
    }
    let q = solve(&t).unwrap();
    let (cut, fill) = (q["stages"][0]["cut"].as_f64().unwrap(), q["stages"][0]["fill"].as_f64().unwrap());
    assert!(by > 0.1 && (cut - fill).abs() < 0.01 * cut, "{by} {cut} {fill}");

    // çizim ve pafta
    let count = || w.editor().doc().entities.len();
    let before = count();
    let sheet = json!({ "layer": "KAZI", "lines": ["not"], "table": [["Alan", "Kazı"], ["A", "12.0"]] });
    run(&w, json!({ "do": "solve", "settings": s, "draw": sheet })).unwrap();
    let e = w.editor();
    let layers: std::collections::BTreeSet<String> =
        e.doc().entities.iter().skip(before).filter_map(|x| Some(e.doc().name(x.layer())?.to_owned())).collect();
    drop(e);
    for l in ["KAZI_TEMEL", "KAZI_TABAN", "KAZI_UST", "KAZI_TARAMA", "KAZI_PLATFORM", "KAZI_YAZI", "KAZI_CIZELGE", "KAZI_PARSEL"] {
        assert!(layers.contains(l), "{l} yok: {layers:?}");
    }
    w.editor().undo();
    let dir = std::env::temp_dir().join(format!("pegax-kazi-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let words = words();
    let r =
        run(&w, json!({ "do": "plan", "settings": s, "sheet": {}, "words": words, "draw": sheet, "path": dir.join("plan.pdf") })).unwrap();
    assert_eq!(r["pages"], 1);
    assert!(std::fs::read(dir.join("plan.pdf")).unwrap().starts_with(b"%PDF"));
    s["interval"] = json!(20.0);
    let r = run(&w, json!({ "do": "sections", "settings": s, "sheet": {}, "words": words, "path": dir.join("kesit.pdf") })).unwrap();
    assert!(r["sections"].as_u64().unwrap() > 8, "{r}");

    // sade model: hacmi kazınınkidir
    let stage = json!({ "do": "mesh", "settings": s, "stage": 1, "most": 0.02, "layer": "MODEL", "path": dir.join("model.xml") });
    let m = run(&w, stage).unwrap();
    assert!(m["after"].as_u64().unwrap() < m["before"].as_u64().unwrap() / 2, "{m}");
    let net = m["cut"].as_f64().unwrap() - m["fill"].as_f64().unwrap();
    let whole = n("terasman_kazi") + n("temel_birlesik") - n("terasman_dolgu");
    assert!(m["deviation"].as_f64().unwrap() <= 0.02 + 1e-9 && (net - whole).abs() < 0.01 * whole, "{net} {whole} {m}");
    std::fs::remove_dir_all(&dir).unwrap();

    // aplikasyon: dört köşenin tabanı taban kotunda, üstü önceki yüzeyde
    let r = run(&w, json!({ "do": "stakes", "settings": s, "step": 0.0, "layer": "APLIKASYON" })).unwrap();
    let list = r["points"].as_array().unwrap();
    let own: Vec<_> = list.iter().filter(|p| p["area"] == pits[1]["name"]).collect();
    let floor: Vec<_> = own.iter().filter(|p| p["kind"] == "taban").collect();
    assert_eq!(floor.len(), pits[1]["ring"].as_array().unwrap().len());
    assert!(floor.iter().all(|p| p["at"][2] == pits[1]["level"]));
    assert!(own.len() > floor.len());
    let from = count() - list.len();
    assert_eq!(w.editor().doc().entities.iter().skip(from).filter(|e| e.kind() == Kind::Point).count(), list.len());
}

#[test]
fn trenches_and_the_interim_survey() {
    let (w, _) = work();
    let line = {
        let e = w.editor();
        e.on_layers(&[]).into_iter().find(|i| e.entity(*i).unwrap().layer.as_deref() == Some("BORU")).unwrap()
    };
    let r = run(&w, json!({ "do": "trench", "ids": [line, 0], "depth": 2.0, "width": 1.0, "slope": 0.0, "surface": null })).unwrap();
    assert_eq!((r["areas"].as_array().unwrap().len(), &r["other"]), (1, &json!(1)));
    let s = json!({ "stages": [{ "areas": r["areas"] }] });
    let v = run(&w, json!({ "do": "solve", "settings": s })).unwrap()["stages"][0]["cut"].as_f64().unwrap();
    // uçları 2 m derin, 40 m, 1 m geniş; zemin arada düz değildir: derinliğin çizgi boyunca toplamı
    let path = &r["areas"][0]["path"];
    let z = |i: usize| path[i][2].as_f64().unwrap();
    let along: Vec<[f64; 2]> = (0..4000).map(|i| [5.0 + (i as f64 + 0.5) * 0.01, 5.0]).collect();
    let ground = w.current_terrain().heights(&along);
    let want: f64 = along.iter().zip(ground).map(|(p, g)| (g.unwrap() - z(0) - (z(1) - z(0)) * (p[0] - 5.0) / 40.0).max(0.0) * 0.01).sum();
    assert!((v - want).abs() < 0.01 * want, "{v} {want}");
    // ölçü yüzeyi seçilmemiş
    let e = run(&w, json!({ "do": "interim", "settings": s, "stage": 0 })).unwrap_err();
    assert_eq!(e.code, "dig_measured");
    // hiç kazılmamış: ölçü zeminin kendisi
    let named = json!({
        "ground": { "kind": "points", "layer": layer(&w) },
        "surfaces": [{ "id": 7, "name": "ölçü", "inputs": [{ "kind": "points", "layer": layer(&w) }] }],
    });
    w.update_terrain(&serde_json::from_value(named).unwrap());
    let mut s = s;
    s["measured"] = json!(7);
    let r = run(&w, json!({ "do": "interim", "settings": s, "stage": 0 })).unwrap();
    near(&r["project"]["cutDone"], 0.0, 1e-6, "yapılan");
    near(&r["project"]["cutLeft"], v, 1e-6, "kalan");
}

/// Çizimdeki çizgi ve kapalı çoklu çizgi: köşeleri alınır, köşe kotları ve şevleri verilir, kazılır, yüzey ve plan olur.
#[test]
fn a_drawn_line_becomes_an_excavation() {
    let w = Work::blank().0;
    let p = (0..31 * 31).map(|k| [(k % 31) as f64 * 10.0 - 100.0, (k / 31) as f64 * 10.0 - 100.0, 100.0]);
    let mut list: Vec<Entity> = p.map(|p| Entity { layer: Some("ZEMIN".into()), ..Entity::new(Kind::Point, p.to_vec(), vec![]) }).collect();
    let n = list.len() as u32;
    let v = |p: &[[f64; 3]]| p.iter().map(|p| [p[0], p[1], p[2], 0.0]).collect::<Vec<_>>();
    // kapalı, iki köşesi kotlu üç boyutlu çizgi; açık çizgi; ters yönde çizilmiş iki parça; daire
    list.push(path(&v(&[[0.0, 0.0, 98.0], [20.0, 0.0, 96.0], [20.0, 20.0, 96.0], [0.0, 20.0, 98.0]]), true).unwrap());
    list.push(path(&v(&[[40.0, 0.0, 0.0], [90.0, 0.0, 0.0], [140.0, 0.0, 0.0]]), false).unwrap());
    list.push(Entity::new(Kind::Line, vec![40.0, 60.0, 98.0, 90.0, 60.0, 97.0], vec![]));
    list.push(Entity::new(Kind::Line, vec![90.0, 110.0, 0.0, 90.0, 60.0, 0.0], vec![]));
    list.push(Entity::new(Kind::Circle, vec![0.0, 100.0, 0.0, 10.0], vec![]));
    w.editor().commit(vec![], &list).unwrap();
    w.update_terrain(&serde_json::from_value(json!({ "ground": { "kind": "points", "layer": layer(&w) } })).unwrap());
    let get = |ids: &[u32]| run(&w, json!({ "do": "objects", "ids": ids })).unwrap();
    let r = get(&[n, n + 1, 0]);
    assert_eq!((r["areas"].as_array().unwrap().len(), &r["other"]), (2, &json!(1)));
    let [pit, line] = [&r["areas"][0], &r["areas"][1]];
    assert_eq!((&pit["kind"], &pit["levels"]), (&json!("platform"), &json!([98.0, 96.0, 96.0, 98.0])));
    assert_eq!((&line["kind"], &line["levels"], line["path"].as_array().unwrap().len()), (&json!("line"), &json!([null, null, null]), 3));
    // uçları birleşen iki çizgi tek hattır, ikisinin birleştiği köşenin kotu birincidendir
    let l = &get(&[n + 2, n + 3])["areas"];
    assert_eq!((l.as_array().unwrap().len(), &l[0]["levels"]), (1, &json!([98.0, 97.0, null])));
    assert_eq!(l[0]["path"][2], json!([90.0, 110.0, 0.0]));
    // dairenin kirişleri 2 cm sehimlidir
    let ring: Vec<[f64; 2]> = serde_json::from_value(get(&[n + 4])["areas"][0]["ring"].clone()).unwrap();
    assert!((12..80).contains(&ring.len()), "{}", ring.len());
    assert_eq!(run(&w, json!({ "do": "objects", "ids": [0] })).unwrap_err().code, "dig_no_line");
    assert_eq!(run(&w, json!({ "do": "heights", "points": [[1.0, 2.0], [900.0, 0.0]], "surface": null })).unwrap(), json!([100.0, null]));

    let solve = |areas: Value| run(&w, json!({ "do": "solve", "settings": { "stages": [{ "areas": areas }] } }));
    // alan: köşe kotları 98–96, dik: ortalama 3 m
    let with = |a: &Value, by: Value| {
        let mut a = a.clone();
        by.as_object().unwrap().iter().for_each(|(k, v)| a[k] = v.clone());
        a
    };
    let r = solve(json!([with(pit, json!({ "slope": 0.0 }))])).unwrap();
    near(&r["stages"][0]["cut"], 1200.0, 4.0, "köşe kotlu alan");
    // hat: başta 2 m kazı, sonda 2 m dolgu, aradaki köşe boş; sol 3 sağ 2 m, dik
    let open = with(line, json!({ "levels": [98.0, null, 102.0], "widths": [3.0, 2.0], "slope": 0.0, "fillSlope": 0.0 }));
    let r = solve(json!([open])).unwrap();
    near(&r["stages"][0]["cut"], 250.0, 2.0, "hat kazı");
    near(&r["stages"][0]["fill"], 250.0, 2.0, "hat dolgu");
    // kesit hattın eksenine dik ve ortasındadır
    let ends = &r["section"]["ends"];
    assert_eq!((ends[0][0].as_f64(), ends[1][0].as_f64()), (Some(65.0), Some(65.0)));
    // kotu verilmemiş hat hesaplanmaz
    assert_eq!(solve(json!([with(line, json!({ "widths": [3.0, 2.0] }))])).unwrap_err().code, "dig_invalid");
    // dengeli kot: 3 m kazıdaki hat, yarısı kazı yarısı dolgu olana dek yükselir
    let low = with(line, json!({ "levels": [95.0, null, 99.0], "widths": [3.0, 3.0], "slope": 1.0, "fillSlope": 1.0 }));
    let by = run(&w, json!({ "do": "balance", "settings": { "stages": [{ "areas": [low] }] }, "stage": 0 })).unwrap();
    near(&by["by"], 3.0, 0.02, "denge");
    // yüzey: hacmi hesabınkiyle aynıdır; plan ve aplikasyon
    let sloped = with(line, json!({ "name": "H1", "levels": [97.0, null, 97.0], "widths": [3.0, 3.0], "slope": 1.0 }));
    let s = json!({ "stages": [{ "areas": [sloped] }] });
    let cut = run(&w, json!({ "do": "solve", "settings": s })).unwrap()["stages"][0]["cut"].as_f64().unwrap();
    // gövde (6·3 + 9)·100, uçlar 6·9/2·2 ve bir koni
    near(&json!(cut), 2700.0 + 54.0 + std::f64::consts::PI * 9.0, 12.0, "şevli hat");
    let m = run(&w, json!({ "do": "mesh", "settings": s, "stage": 0, "most": 0.05, "path": null, "layer": "KAZI" })).unwrap();
    near(&m["cut"], cut, cut * 0.02, "yüzeyin hacmi");
    let before = w.editor().doc().entities.len();
    run(&w, json!({ "do": "solve", "settings": s, "draw": { "layer": "KAZI", "lines": [], "table": [] } })).unwrap();
    assert!(w.editor().doc().entities.len() > before);
    let k = run(&w, json!({ "do": "stakes", "settings": s, "step": 0.0, "layer": null })).unwrap();
    let of = |kind: &str| k["points"].as_array().unwrap().iter().filter(|p| p["kind"] == kind).count();
    assert_eq!((of("eksen"), of("taban")), (3, 6));
}

/// Yol terasmanı: düz zeminde kırmızı çizgi zeminden 1 m aşağıda, üstyapı 0,5 m: taban 1,5 m derin.
#[test]
fn the_road_bench_follows_the_grade_line() {
    let w = Work::blank().0;
    let p = (0..41 * 21).map(|k| [(k % 41) as f64 * 5.0 - 50.0, (k / 41) as f64 * 5.0 - 50.0, 100.0]);
    let list: Vec<Entity> = p.map(|p| Entity { layer: Some("ZEMIN".into()), ..Entity::new(Kind::Point, p.to_vec(), vec![]) }).collect();
    w.editor().commit(vec![], &list).unwrap();
    let road = |z: f64| json!({ "pis": [{"x":0,"y":0}, {"x":100,"y":0}], "pvis": [{"s":0,"z":z}, {"s":100,"z":z}], "lanes": 3.0, "shoulder": 1.0, "crossfall": 0.0, "pavement": 0.5 });
    let set = |z: f64| {
        let s = json!({ "ground": { "kind": "points", "layer": layer(&w) }, "road": road(z), "roadId": 4 });
        w.update_terrain(&serde_json::from_value(s).unwrap());
    };
    set(99.0);
    let s = |r: Value| json!({ "do": "solve", "settings": { "stages": [{ "roads": [r] }] } });
    // 8 m taban, 1:1: orta kısım (8·h + h²)·100, uçlarda şevin devamı
    let cut = |r: Value| run(&w, s(r)).unwrap()["stages"][0]["cut"].as_f64().unwrap();
    let want = |h: f64, b: f64| (b * h + h * h) * 100.0 + b * h * h + std::f64::consts::PI * h * h * h / 3.0;
    let one = json!({ "road": 4, "cut": 1.0, "fill": 1.5 });
    let v = cut(one.clone());
    assert!((v - want(1.5, 8.0)).abs() < 0.005 * v, "{v} {}", want(1.5, 8.0));
    // elle genişlik ve kalınlık
    let v = cut(json!({ "road": null, "width": 10.0, "depth": 1.0, "cut": 1.0, "fill": 1.5 }));
    assert!((v - want(2.0, 10.0)).abs() < 0.005 * v, "{v}");
    // kırmızı çizgi değişince terasman da değişir
    set(98.0);
    let v = cut(one);
    assert!((v - want(2.5, 8.0)).abs() < 0.005 * v, "{v}");
    assert_eq!(run(&w, s(json!({ "road": 9, "cut": 1.0, "fill": 1.5 }))).unwrap_err().code, "road_none");
}

fn words() -> Value {
    let names = [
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
    ];
    let mut v: serde_json::Map<String, Value> = names.iter().map(|n| ((*n).to_owned(), json!(n))).collect();
    v.insert("decimal".into(), json!("."));
    v.insert("systemName".into(), json!("-"));
    v.into()
}
