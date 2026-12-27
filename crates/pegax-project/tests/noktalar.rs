//! Noktaların toplu işleri ve adlı yüzeylerin çizimle bağı.

use pegax_model::{Entity, Kind};
use pegax_project::{Task, Work};
use serde_json::{json, Value};

type P3 = [f64; 3];
fn point(name: &str, p: P3, layer: &str, code: &str) -> Entity {
    let some = |s: &str| Some(s.to_owned()).filter(|s| !s.is_empty());
    Entity { s: vec![some(name), some(code)], layer: Some(layer.into()), ..Entity::new(Kind::Point, p.to_vec(), vec![]) }
}
fn text(p: [f64; 2], s: &str) -> Entity {
    let i = vec![0, 0, 0, pegax_model::NameId::NONE.0 as i32, 0];
    Entity { s: vec![Some(s.into())], ..Entity::new(Kind::Text, vec![p[0], p[1], 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0], i) }
}
fn poly(p: &[P3], closed: bool, layer: &str) -> Entity {
    let f = p.iter().flat_map(|p| [p[0], p[1], p[2], 0.0]).collect();
    Entity {
        layer: Some(layer.into()),
        ..Entity::new(Kind::Polyline, f, [8 | closed as i32, 0, 0].into_iter().chain(p.iter().map(|_| 32)).collect())
    }
}
fn add(w: &Work, list: &[Entity]) -> Vec<u32> {
    w.editor().commit(vec![], list).unwrap()
}
fn run(w: &Work, module: &str, job: Value) -> Result<Value, String> {
    let task: Task = serde_json::from_value(json!({"module": module, "job": job})).unwrap();
    w.run(task).map_err(|e| e.code.to_owned())
}
fn ids(v: &Value) -> Vec<u32> {
    serde_json::from_value(v["ids"].clone()).unwrap()
}
fn rows(w: &Work) -> Vec<Vec<Value>> {
    serde_json::from_value(run(w, "points", json!({"do": "list"})).unwrap()).unwrap()
}
fn close(a: f64, b: f64, by: f64, what: &str) {
    assert!((a - b).abs() <= by, "{what}: {a} beklenen {b}");
}
fn csv(name: &str) -> Vec<Vec<String>> {
    let p = format!("{}/../../tasarim/v3/referans/nokta/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(p)
        .unwrap()
        .lines()
        .skip(1)
        .filter(|l| !l.is_empty())
        .map(|l| l.split(',').map(str::to_owned).collect())
        .collect()
}

/// Referans: ters yazılmış liste düzeltilir, ötelenir, yuvarlanır, yeniden numaralanır; tek adımda geri alınır, özgüne dönülür.
#[test]
fn the_reference_list_in_the_drawing() {
    let w = Work::blank().0;
    let raw = csv("ham.csv");
    let n = |s: &String| s.parse::<f64>().unwrap();
    let list: Vec<Entity> = raw.iter().map(|r| point(&r[0], [n(&r[1]), n(&r[2]), r[3].parse().unwrap_or(f64::NAN)], "N", &r[4])).collect();
    let made = add(&w, &list);
    // numara, seçimin sırasıyla verilir: referanstaki sıra
    let want = csv("beklenen.csv");
    let all: Vec<u32> = want.iter().map(|r| made[raw.iter().position(|h| h[0] == r[0]).unwrap()]).collect();
    let steps = json!([
        {"op": "swap"}, {"op": "shift", "dy": 0.120, "dx": -0.085}, {"op": "raise", "dz": 1.250},
        {"op": "number", "prefix": "P.", "start": 101, "step": 1, "width": 0, "order": "list"}
    ]);
    let p = run(&w, "points", json!({"do": "preview", "ids": all, "steps": steps})).unwrap();
    assert_eq!((p["count"].as_u64().unwrap() as usize, p["clashCount"].as_u64().unwrap()), (all.len(), 0));
    assert_eq!(rows(&w)[0][2], json!(n(&raw[0][1])), "önizleme değiştirmez");
    run(&w, "points", json!({"do": "apply", "ids": all, "steps": steps})).unwrap();
    let now = rows(&w);
    assert_eq!(now.len(), want.len());
    for r in &want {
        let have = now.iter().find(|h| h[1] == json!(r[1])).unwrap_or_else(|| panic!("{} yok", r[1]));
        for (k, c) in [(2, 2), (3, 3), (4, 4)] {
            close(have[k].as_f64().unwrap(), n(&r[c]), 0.001, &r[1]);
        }
        assert_eq!(have[5], json!(r[5]));
    }
    assert!(w.editor().undo());
    assert_eq!(rows(&w)[0][1], json!(raw[0][0]));
}

#[test]
fn levels_from_surface_text_and_the_table() {
    let w = Work::blank().0;
    let ground: Vec<Entity> = (0..36)
        .map(|k| [(k % 6) as f64 * 10.0, (k / 6) as f64 * 10.0])
        .map(|[x, y]| point("", [x, y, 100.0 + x / 10.0], "Z", ""))
        .collect();
    add(&w, &ground);
    let layer = w.current_terrain().choices().iter().find(|c| c.layer == "Z").unwrap().source;
    let layer = serde_json::to_value(layer).unwrap()["layer"].clone();
    let settings = json!({"surfaces": [{"id": 7, "name": "Arazi", "inputs": [{"kind": "points", "layer": layer}]}]});
    let r = w.update_terrain(&serde_json::from_value(settings).unwrap());
    close(r.surfaces[0].info.as_ref().unwrap().area, 2500.0, 1e-6, "alan");
    let own = add(
        &w,
        &[point("1", [15.0, 15.0, f64::NAN], "N", ""), point("2", [900.0, 5.0, f64::NAN], "N", ""), point("3", [25.0, 22.0, 5.0], "N", "")],
    );
    // yüzeyden kot: dışarıdaki nokta sayılır, değişmez
    let r = run(&w, "points", json!({"do": "apply", "ids": own, "surface": 7, "steps": [{"op": "drape"}]})).unwrap();
    assert_eq!((r["steps"][0]["changed"].as_u64(), r["steps"][0]["skipped"].as_u64()), (Some(2), Some(1)));
    let z = |name: &str| rows(&w).iter().find(|r| r[1] == json!(name)).unwrap()[4].as_f64();
    close(z("1").unwrap(), 101.5, 1e-9, "yüzeyden");
    close(z("3").unwrap(), 102.5, 1e-9, "yüzeyden");
    assert_eq!(z("2"), None);
    // yazıdan kot
    add(&w, &[text([901.0, 5.0], "98,75")]);
    let id = |name: &str| rows(&w).iter().find(|r| r[1] == json!(name)).unwrap()[0].clone();
    run(&w, "points", json!({"do": "apply", "ids": [id("2")], "steps": [{"op": "levelText", "max": 5.0}]})).unwrap();
    assert_eq!(z("2"), Some(98.75));
    // tablo hücresi; çakışan ad yazılmaz
    run(&w, "points", json!({"do": "set", "id": id("2"), "cell": "name", "value": "P2"})).unwrap();
    assert_eq!(run(&w, "points", json!({"do": "set", "id": id("P2"), "cell": "name", "value": "1"})).unwrap_err(), "point_clash");
    run(&w, "points", json!({"do": "set", "id": id("P2"), "cell": "z", "value": "101,5"})).unwrap();
    assert_eq!(z("P2"), Some(101.5));
    // ızgara: yalnız yüzeyin içinde, kotu yüzeyden
    let ring = [[0.0, 0.0], [21.0, 0.0], [21.0, 21.0], [0.0, 21.0]];
    let job = json!({"do": "make", "make": {"how": "grid", "step": 10.0, "ring": ring}, "layer": "IZGARA", "prefix": "G", "start": 1, "code": "", "surface": 7});
    let made = run(&w, "points", job).unwrap();
    assert_eq!(ids(&made).len(), 9);
    for r in rows(&w).iter().filter(|r| r[6] == json!("IZGARA")) {
        close(r[4].as_f64().unwrap(), 100.0 + r[2].as_f64().unwrap() / 10.0, 1e-9, "ızgara");
    }
}

#[test]
fn points_from_lines_and_finding_faults() {
    let w = Work::blank().0;
    let line = add(&w, &[poly(&[[0.0, 0.0, 10.0], [30.0, 0.0, 13.0], [30.0, 40.0, 17.0]], false, "HAT")]);
    let make = |how: Value, start: u32| json!({"do": "make", "make": how, "layer": "N", "prefix": "K", "start": start, "code": "AG"});
    assert_eq!(ids(&run(&w, "points", make(json!({"how": "corners", "ids": line}), 1)).unwrap()).len(), 3);
    let along = run(&w, "points", make(json!({"how": "along", "ids": line, "step": 20.0}), 1)).unwrap();
    let have: Vec<Vec<Value>> = rows(&w).into_iter().filter(|r| ids(&along).contains(&(r[0].as_u64().unwrap() as u32))).collect();
    // 0, 20, 40, 60 ve uç; K1–K3 dolu olduğundan K4'ten
    assert_eq!(have.iter().map(|r| r[1].as_str().unwrap().to_owned()).collect::<Vec<_>>(), ["K4", "K5", "K6", "K7", "K8"]);
    assert_eq!(have[2][2..5], [json!(30.0), json!(10.0), json!(14.0)]);
    let find = |what: &str| ids(&run(&w, "points", json!({"do": "find", "what": what})).unwrap());
    // ilk ve son nokta köşe noktalarıyla aynı yerdedir
    assert_eq!(find("place").len(), 2);
    add(&w, &[point("K1", [500.0, 0.0, 0.0], "N", ""), point("X", [501.0, 0.0, f64::NAN], "N", "")]);
    assert_eq!((find("name").len(), find("level").len()), (2, 2));
}

#[test]
fn surveyed_points_return_to_their_original() {
    let w = Work::blank().0;
    let p = std::env::temp_dir().join(format!("pegax-ozgun-{}.txt", std::process::id()));
    std::fs::write(&p, "A1 100.5 200.25 10.125\nA2 110 210 11\n").unwrap();
    run(&w, "survey", json!({"do": "import", "path": p, "format": null, "crs": 5254, "geoid": false, "average": false, "layer": "OLCU"}))
        .unwrap();
    let _ = std::fs::remove_file(p);
    let all: Vec<u32> = rows(&w).iter().map(|r| r[0].as_u64().unwrap() as u32).collect();
    assert_eq!(all.len(), 2);
    let r = run(&w, "points", json!({"do": "apply", "ids": all, "steps": [{"op": "shift", "dy": 5, "dx": -3}, {"op": "raise", "dz": 1}, {"op": "affix", "prefix": "Q", "suffix": ""}]})).unwrap();
    assert_eq!(rows(&w)[0][1..5], [json!("QA1"), json!(105.5), json!(197.25), json!(11.125)]);
    let r = run(&w, "points", json!({"do": "original", "ids": ids(&r)})).unwrap();
    assert_eq!(r["without"], json!(0));
    assert_eq!(rows(&w)[0][1..5], [json!("A1"), json!(100.5), json!(200.25), json!(10.125)]);
    let hand = add(&w, &[point("E", [0.0, 0.0, 1.0], "N", "")]);
    assert_eq!(run(&w, "points", json!({"do": "original", "ids": hand})).unwrap_err(), "point_original");
}

#[test]
fn surface_jobs_on_the_drawing() {
    let w = Work::blank().0;
    let ground: Vec<Entity> = (0..121)
        .map(|k| [(k % 11) as f64 * 10.0, (k / 11) as f64 * 10.0])
        .map(|[x, y]| point("", [x, y, 100.0 + x / 10.0], "Z", ""))
        .collect();
    add(&w, &ground);
    w.editor().set_group("ZEMİN", &(0..121).collect::<Vec<_>>()).unwrap();
    let mut s: pegax_terrain::Settings = serde_json::from_value(json!({
        "ground": {"kind": "named", "id": 1},
        "surfaces": [{"id": 1, "name": "Arazi", "inputs": [{"kind": "group", "name": "ZEMİN"}], "style": {"interval": 1.0, "shade": "level", "labelGap": 30.0, "labelHeight": 1.0}}]
    })).unwrap();
    assert_eq!(w.update_terrain(&s).surface.unwrap().triangles, 200);
    let square = [[20.0, 20.0, 0.0], [40.0, 20.0, 0.0], [40.0, 40.0, 0.0], [20.0, 40.0, 0.0]];
    let lines = add(&w, &[poly(&square, true, "S"), poly(&[[5.0, 5.0, 0.0], [35.0, 5.0, 0.0], [35.0, 45.0, 0.0]], false, "K")]);
    let rings: Vec<Vec<[f64; 2]>> = serde_json::from_value(run(&w, "surface", json!({"do": "rings", "ids": lines})).unwrap()).unwrap();
    assert_eq!(rings, [square.map(|p| [p[0], p[1]]).to_vec()]);
    // kotsuz çizginin kotu yüzeyden
    let l: Vec<Vec<P3>> = serde_json::from_value(run(&w, "surface", json!({"do": "lines", "ids": [lines[1]], "id": 1})).unwrap()).unwrap();
    assert_eq!(l[0].iter().map(|p| p[2]).collect::<Vec<_>>(), [100.5, 103.5, 103.5]);
    s.surfaces[0].holes = rings;
    close(w.update_terrain(&s).surface.unwrap().area, 9600.0, 1e-6, "delikli alan");
    // kırık hat kotları iki uçtan eğimle
    let r = run(&w, "surface", json!({"do": "grade", "ids": [lines[1]], "from": 50.0, "to": 57.0})).unwrap();
    assert_eq!(w.editor().doc().entities.get(ids(&r)[0] as usize).f().chunks(4).map(|p| p[2]).collect::<Vec<_>>(), [50.0, 53.0, 57.0]);
    // kontrol ölçüsü
    let c = add(
        &w,
        &[
            point("K1", [55.0, 55.0, 105.6], "KONTROL", ""),
            point("K2", [15.0, 75.0, 101.45], "KONTROL", ""),
            point("K3", [30.0, 30.0, 1.0], "KONTROL", ""),
        ],
    );
    let r = run(&w, "surface", json!({"do": "compare", "id": 1, "points": c})).unwrap();
    assert_eq!((r["count"].as_u64(), r["outside"].as_u64(), r["rows"][0][1].as_str()), (Some(3), Some(1), Some("K1")));
    close(r["max"].as_f64().unwrap(), 0.1, 1e-9, "en büyük");
    close(r["mean"].as_f64().unwrap(), 0.025, 1e-9, "ortalama");
    // su yolu, eğriler ve lejant çizime; her biri tek adım
    let r = run(&w, "surface", json!({"do": "water", "id": 1, "x": 77.0, "y": 63.0, "layer": "SU"})).unwrap();
    close(r["length"].as_f64().unwrap(), 77.0, 1e-6, "su yolu");
    let on = |w: &Work, l: &str| {
        let e = w.editor();
        let d = e.doc();
        d.entities.iter().filter(|e| !e.is_deleted() && d.name(e.layer()) == Some(l)).count()
    };
    assert_eq!(on(&w, "SU"), 1);
    run(&w, "surface", json!({"do": "contours"})).unwrap();
    assert!(on(&w, "ESYUKSELTI_ARA") >= 7 && on(&w, "ESYUKSELTI_ANA") >= 1 && on(&w, "ESYUKSELTI_KOT") >= 3);
    run(&w, "surface", json!({"do": "legend", "at": [200.0, 100.0], "row": 4.0, "title": "Kot"})).unwrap();
    assert!(on(&w, "KOT_LEJANT") > 8);
    assert!(w.editor().undo() && on(&w, "KOT_LEJANT") == 0);
    assert!(w.editor().undo() && on(&w, "ESYUKSELTI_ARA") == 0);
    // sade model: düzlem iki üçgene yakın iner, sapma sınırın altında; üç biçimde de okunur
    s.surfaces[0].holes.clear();
    w.update_terrain(&s);
    for name in ["sade.dwg", "sade.ncz", "sade.xml"] {
        let p = std::env::temp_dir().join(format!("pegax-{}-{name}", std::process::id()));
        let r = run(&w, "surface", json!({"do": "simplify", "id": 1, "most": 0.05, "path": p, "layer": "SADE"})).unwrap();
        assert!(r["after"].as_u64().unwrap() < r["before"].as_u64().unwrap() && r["deviation"].as_f64().unwrap() <= 0.05);
        let back = Work::open(p.clone()).unwrap().0;
        assert!(back.current_terrain().choices().iter().any(|c| c.count as u64 == r["after"].as_u64().unwrap()), "{name}");
        let _ = std::fs::remove_file(p);
    }
}
