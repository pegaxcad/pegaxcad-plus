//! Kadastro modülü, alanları elle bulunan örnek çizimde (`referans/sentetik_kadastro.py`).

use pegax_project::{Task, Work};
use serde_json::{json, Value};
use std::path::Path;

const PI: f64 = std::f64::consts::PI;

fn open() -> Work {
    Work::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/kadastro/duzenleme.dxf")).unwrap().0
}
fn run(w: &Work, job: Value) -> Result<Value, (String, String)> {
    let task: Task = serde_json::from_value(json!({ "module": "cadastre", "job": job })).unwrap();
    w.run(task).map_err(|e| (e.code.to_owned(), e.detail))
}
fn settings() -> Value {
    json!({ "parcels": "PARSEL", "names": "PARSEL_NO", "public": ["UMUMI"], "site": "SINIR", "plots": "imar", "plotNames": "IMAR_NO", "zone": "KAMU" })
}
fn with(change: Value) -> Value {
    let mut s = settings();
    s.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
    s
}
fn near(v: &Value, want: f64) {
    assert!((v.as_f64().unwrap() - want).abs() < 2e-3, "{v} {want}");
}
fn at(x: f64, y: f64) -> Value {
    json!([465_000.0 + x, 4_204_000.0 + y])
}
fn undo(w: &Work) {
    w.edit(serde_json::from_value(json!({ "cmd": "undo" })).unwrap()).unwrap();
}

#[test]
fn parcels_and_registered_areas() {
    let w = open();
    let r = run(
        &w,
        json!({ "do": "list", "settings": with(json!({ "titles": "101/1 4.810,50\n101/2 7300 terk=5 muaf\nyok/1 5\n101/3 x\n" })) }),
    )
    .unwrap();
    let names: Vec<&str> = r["rows"].as_array().unwrap().iter().map(|r| r["name"].as_str().unwrap()).collect();
    assert_eq!(names, ["101/1", "101/2", "101/3", "101/4", "102/1"]);
    near(&r["rows"][4]["area"], 600.0 + 50.0 * PI);
    // 4800 m² için sınır 8,8 + 3800·0,004 = 24
    near(&r["rows"][0]["range"][0], 4776.0);
    assert_eq!((&r["rows"][0]["ok"], &r["rows"][1]["ok"], &r["rows"][3]["ok"]), (&json!(true), &json!(false), &Value::Null));
    assert_eq!((&r["bad"], &r["unknown"]), (&json!([4]), &json!(["yok/1"])));
    // çizgi ağı
    let r = run(&w, json!({ "do": "list", "settings": { "parcels": "AG", "network": true } })).unwrap();
    let mut areas: Vec<f64> = r["rows"].as_array().unwrap().iter().map(|r| r["area"].as_f64().unwrap().round()).collect();
    areas.sort_by(f64::total_cmp);
    assert_eq!(areas, [450.0, 750.0]);
    assert_eq!(run(&w, json!({ "do": "list", "settings": { "parcels": "YOK" } })).unwrap_err(), ("cad_empty".into(), "YOK".into()));
    assert_eq!(run(&w, json!({ "do": "list", "settings": {} })).unwrap_err().0, "cad_layer");
}

#[test]
fn split_replaces_the_parcel_and_merge_restores_it() {
    let w = open();
    let list = |w: &Work| run(w, json!({ "do": "list", "settings": settings() })).unwrap();
    // yarım daire başlıklı parsel cepheden ortadan bölünür; parçaların yayı yay kalır
    let job = |draw: bool| json!({ "do": "split", "settings": settings(), "at": at(229.0, 1.0), "way": "across", "by": "count", "sizes": [2], "draw": draw });
    let r = run(&w, job(false)).unwrap();
    assert_eq!((&r["name"], &r["rows"][1]["name"], &r["rows"].as_array().unwrap().len()), (&json!("102/1"), &json!("102/1-B"), &2));
    near(&r["rows"][0]["area"], 300.0 + 25.0 * PI);
    assert_eq!(r["line"], json!([at(220.0, 0.0), at(240.0, 0.0)]));
    // köşeden: 101/1'in (0, 0) köşesinden 1200 m² = 80·30/2
    let r = run(&w, json!({ "do": "split", "settings": settings(), "at": at(1.0, 1.0), "near": 2.0, "way": "point", "by": "areas", "sizes": [1200.0], "draw": false })).unwrap();
    assert_eq!(r["line"][0], at(0.0, 0.0));
    assert!(r["rows"][0]["rings"][0].as_array().unwrap().contains(&at(80.0, 30.0)));
    assert_eq!(list(&w)["count"], 5);
    run(&w, job(true)).unwrap();
    let l = list(&w);
    assert_eq!(l["count"], 6);
    near(&l["rows"][5]["area"], 300.0 + 25.0 * PI);
    let id = w.editor().on_layers(&[]).pop().unwrap();
    let arc = w.editor().entity(id - 1).unwrap();
    assert_eq!(arc.f.len(), 1 + 4 * 3);
    // tevhit
    let merge = |a: Value, draw: bool| json!({ "do": "merge", "settings": settings(), "at": a, "draw": draw });
    let r = run(&w, merge(json!([at(225.0, 10.0), at(235.0, 10.0)]), true)).unwrap();
    assert_eq!((&r["ready"], &r["name"]), (&json!(true), &json!("102/1-A+102/1-B")));
    near(&r["area"], 600.0 + 50.0 * PI);
    near(&list(&w)["rows"][4]["area"], 600.0 + 50.0 * PI);
    undo(&w);
    undo(&w);
    assert_eq!(list(&w)["count"], 5);
    let apart = json!([at(10.0, 10.0), at(150.0, 100.0)]);
    assert_eq!(run(&w, merge(apart.clone(), false)).unwrap()["ready"], false);
    assert_eq!(run(&w, merge(apart, true)).unwrap_err().0, "cad_apart");
    assert_eq!(run(&w, merge(json!([at(900.0, 0.0)]), false)).unwrap_err().0, "cad_nothing");
}

#[test]
fn expropriation() {
    let w = open();
    let r = run(&w, json!({ "do": "taking", "settings": with(json!({ "titles": "101/1 4810" })), "draw": "KAMULASTIRMA" })).unwrap();
    let got: Vec<_> = r["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["name"].as_str().unwrap(), r["taken"].as_f64().unwrap().round(), r["left"].as_f64().unwrap().round()))
        .collect();
    assert_eq!(got, [("101/1", 600.0, 4210.0), ("101/2", 1200.0, 6000.0), ("101/3", 180.0, 6540.0)]);
    let t = run(&w, json!({ "do": "list", "settings": { "parcels": "KAMULASTIRMA" } })).unwrap();
    near(&t["area"], 1980.0);
    assert_eq!(run(&w, json!({ "do": "taking", "settings": with(json!({ "zone": "" })) })).unwrap_err().0, "cad_road");
}

#[test]
fn land_readjustment() {
    let w = open();
    let r = run(&w, json!({ "do": "arrange", "settings": settings(), "draw": "DAGITIM" })).unwrap();
    // umumi 5000, tescil dışı yol 800, parseller 23200 → DOP 4200, oran 0,1810345
    for (k, v) in [
        ("site", 24_000.0),
        ("public", 5000.0),
        ("free", 800.0),
        ("registered", 23_200.0),
        ("plotted", 19_000.0),
        ("need", 4200.0),
        ("gap", 0.0),
    ] {
        near(&r[k], v);
    }
    assert_eq!(r["rate"], 0.1810345);
    let lots: Vec<[i64; 3]> = serde_json::from_value(r["lots"].clone()).unwrap();
    assert_eq!(lots.iter().map(|l| l[2]).sum::<i64>(), 1_900_000);
    assert!(lots.len() < 4 + 6);
    // 101/1 yerinden: hakkı 4800·(1 − oran) ≈ 3931 m², 1/1'in tamamı onundur
    let first = |to: i64| lots.iter().filter(|l| l[1] == to).copied().collect::<Vec<_>>();
    assert_eq!(first(0), [[0, 0, 261_250]]);
    let mine: i64 = lots.iter().filter(|l| l[0] == 0).map(|l| l[2]).sum();
    assert!((mine as f64 / 100.0 - 4800.0 * (1.0 - 4200.0 / 23_200.0)).abs() < 0.02);
    // tapu alanı, terk, muaf ve elle dağıtım
    let s = with(json!({ "titles": "101/2 7200 terk=800\n101/4 4480 muaf", "lots": "101/4 1/1 100\nbozuk" }));
    let r = run(&w, json!({ "do": "arrange", "settings": s })).unwrap();
    // r·4800 + r·8000 − 800 + r·6720 = 4200
    assert_eq!(r["rate"], (5000.0f64 / 19_520.0 * 1e7).round() / 1e7);
    assert_eq!((&r["parcels"][3]["cut"], &r["badLots"]), (&json!(0.0), &json!([2])));
    assert!(r["lots"].as_array().unwrap().contains(&json!([3, 0, 10_000])));
    // sınır %10: gerisi umumi alana isabet eden parsellerden
    let r = run(&w, json!({ "do": "arrange", "settings": with(json!({ "limit": 10.0 })) })).unwrap();
    let sum = |k: &str| r["parcels"].as_array().unwrap().iter().map(|p| p[k].as_f64().unwrap()).sum::<f64>();
    assert_eq!((&r["rate"], &r["wanted"]), (&json!(0.1), &json!(0.1810345)));
    assert!((sum("cut") - 2320.0).abs() < 1e-3 && (sum("taken") - 1880.0).abs() < 1e-3);
    assert_eq!(
        run(&w, json!({ "do": "arrange", "settings": with(json!({ "lots": "101/4 1/1 9000" })) })).unwrap_err(),
        ("cad_over".into(), "101/4".into())
    );
}

/// Yolun şev uçlarından: alan, kesit genişliklerinin yol boyunca toplamıdır; pay iki yanda boy kadar şerit ekler.
#[test]
fn expropriation_along_the_road() {
    let w = Work::blank().0;
    // eğik düzlem arazi
    let points: Vec<Value> = (0..36)
        .map(|k| [(k % 6) as f64 * 100.0, (k / 6) as f64 * 80.0])
        .map(|p| json!({ "kind": "point", "p": [464_900.0 + p[0], 4_203_950.0 + p[1], 100.0 + 0.02 * p[0]], "name": "", "code": "" }))
        .collect();
    w.edit(serde_json::from_value(json!({ "cmd": "add", "layer": "ARAZI", "color": null, "shapes": points })).unwrap()).unwrap();
    let road = json!({
        "ground": { "kind": "points", "layer": null },
        "road": { "start": 0.0, "class": "4", "topo": "mountain",
            "pis": [{ "x": 465040.0, "y": 4204060.0 }, { "x": 465162.0, "y": 4204077.0, "r": 150.0 }, { "x": 465300.0, "y": 4204200.0 }] }
    });
    w.current_terrain().update(&serde_json::from_value(road).unwrap());
    let square = json!({ "cmd": "add", "layer": "PARSEL", "color": null, "shapes": [{ "kind": "path", "closed": true, "points":
        [[464900.0, 4203900.0, 0, 0], [465500.0, 4203900.0, 0, 0], [465500.0, 4204400.0, 0, 0], [464900.0, 4204400.0, 0, 0]] }] });
    w.edit(serde_json::from_value(square).unwrap()).unwrap();
    let taken = |margin: f64| {
        let r = run(&w, json!({ "do": "taking", "settings": { "parcels": "PARSEL", "margin": margin } })).unwrap();
        assert_eq!(r["open"], 0);
        r["rows"][0]["taken"].as_f64().unwrap()
    };
    let works = w.current_terrain().works().unwrap();
    let rows = &works.works.table.rows;
    let width = |i: usize| rows[i].toes[1] - rows[i].toes[0];
    let sum: f64 = (1..rows.len()).map(|i| (width(i) + width(i - 1)) / 2.0 * (rows[i].s - rows[i - 1].s)).sum();
    let length = rows[rows.len() - 1].s - rows[0].s;
    let (a, b) = (taken(0.0), taken(2.0));
    assert!(length > 200.0 && (a / sum - 1.0).abs() < 0.01, "{a} {sum}");
    assert!((b - a - 4.0 * length).abs() < 0.01 * a, "{} {length}", b - a);
}

/// T6.12, T6.13: çizilen parsellerdeki boşluk ve bindirme, alanıyla ve komşularıyla bulunur; ortak köşe taşınınca oluşmaz.
#[test]
fn gaps_and_overlaps_are_marked() {
    let w = Work::blank().0;
    let edit = |r: Value| w.edit(serde_json::from_value(r).unwrap()).unwrap();
    let draw = |name: &str, p: &[[f64; 2]]| {
        let v: Vec<[f64; 4]> = p.iter().map(|p| [465_000.0 + p[0], 4_204_000.0 + p[1], 0.0, 0.0]).collect();
        let mid = [
            465_000.0 + p.iter().map(|p| p[0]).sum::<f64>() / p.len() as f64,
            4_204_000.0 + p.iter().map(|p| p[1]).sum::<f64>() / p.len() as f64,
            0.0,
        ];
        edit(
            json!({ "cmd": "add", "layer": "P", "shapes": [{ "kind": "path", "points": v, "closed": true }, { "kind": "text", "p": mid, "height": 1, "text": name }] }),
        );
    };
    let list = || run(&w, json!({ "do": "list", "settings": { "parcels": "P" } })).unwrap();
    draw("1/1", &[[0.0, 0.0], [50.0, 0.0], [50.0, 40.0], [0.0, 40.0]]);
    draw("1/2", &[[50.0, 0.0], [100.0, 0.0], [100.0, 40.0], [50.0, 40.0]]);
    let r = list();
    assert_eq!(r["flaws"], json!([]));
    near(&r["area"], 4000.0);
    near(&r["rows"][0]["round"], 180.0);
    // ortak köşe taşınır: iki parsel birlikte değişir
    let id = w.editor().on_layers(&[])[0];
    edit(json!({ "cmd": "vertex", "id": id, "index": 1, "to": [465_055.0, 4_204_000.0, 0], "shared": true }));
    let r = list();
    assert_eq!(r["flaws"], json!([]));
    near(&r["area"], 4000.0);
    // 1/3, 1/1'e 0,5 m biner; 1/4 ile 1/2 arasında üçgen boşluk kalır
    draw("1/3", &[[0.0, 39.5], [50.0, 39.5], [50.0, 80.0], [0.0, 80.0]]);
    draw("1/4", &[[50.0, 40.0], [75.0, 42.0], [100.0, 40.0], [100.0, 80.0], [50.0, 80.0]]);
    let r = list();
    let f = r["flaws"].as_array().unwrap();
    assert_eq!(f.len(), 2, "{f:?}");
    assert_eq!((&f[0]["gap"], &f[0]["names"]), (&json!(true), &json!(["1/2", "1/4"])));
    near(&f[0]["area"], 50.0);
    assert_eq!((&f[1]["gap"], &f[1]["names"]), (&json!(false), &json!(["1/1", "1/3"])));
    near(&f[1]["area"], 25.0);
}
