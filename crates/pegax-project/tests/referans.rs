//! Referans dosyalar (Bölüm 9). Örnekler ve PROJ'la bulunan yerleri `referans/sentetik_referans.py`'dendir.

use pegax_model::{Drawing, Kind};
use pegax_project::{Task, Work};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn sample(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata").join(name)
}
fn run(w: &Work, job: Value) -> Value {
    let task: Task = serde_json::from_value(json!({ "module": "refs", "job": job })).unwrap();
    w.run(task).unwrap()
}
fn refused(w: &Work, job: Value) -> &'static str {
    let task: Task = serde_json::from_value(json!({ "module": "refs", "job": job })).unwrap();
    w.run(task).unwrap_err().code
}
struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("pegax-referans-{name}-{}", std::process::id()));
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
fn set(w: &Work, list: &[Value]) -> Vec<Value> {
    run(w, json!({ "do": "set", "list": list, "crs": 5254 })).as_array().unwrap().clone()
}
fn shown(w: &Work) -> Drawing {
    w.references_drawing()
}
fn one(name: &str) -> Value {
    json!({ "id": 1, "path": sample(name) })
}
/// 100 m'lik kare, içinde köşegen, dolu üçgen, yazı ve nokta.
fn square(path: &Path, side: f64) {
    let mut d: Vec<String> = ["0", "SECTION", "2", "ENTITIES"].map(String::from).to_vec();
    let mut put = |s: &str| d.extend(s.split(' ').map(String::from));
    put(&format!("0 LWPOLYLINE 8 SINIR 90 4 70 1 10 0 20 0 10 {side} 20 0 10 {side} 20 {side} 10 0 20 {side}"));
    put("0 LINE 8 YOL 10 0 20 50 30 0 11 100 21 50 31 0");
    put("0 SOLID 8 DOLU 10 0 20 0 30 0 11 100 21 0 31 0 12 0 22 100 32 0 13 0 23 100 33 0");
    put("0 TEXT 8 YAZI 10 10 20 10 40 2 1 iç 0 TEXT 8 YAZI 10 90 20 90 40 2 1 dış");
    put("0 POINT 8 NOKTA 10 20 20 20 30 5 0 ENDSEC 0 EOF");
    std::fs::write(path, d.join("\n")).unwrap();
}
fn length(d: &Drawing, layer: &str) -> f64 {
    let own = d.buckets.iter().filter(|b| d.layers[b.layer as usize].name.ends_with(layer));
    own.flat_map(|b| &b.segs).map(|s| f64::from(s[2] - s[0]).hypot(f64::from(s[3] - s[1]))).sum()
}
fn filled(d: &Drawing) -> f64 {
    let area = |t: &[f32; 6]| {
        let t = t.map(f64::from);
        ((t[2] - t[0]) * (t[5] - t[1]) - (t[4] - t[0]) * (t[3] - t[1])).abs() / 2.0
    };
    d.fills.iter().flat_map(|f| &f.tris).map(area).sum()
}

/// T9.10: ED50 referans, TUREF projede PROJ'un bulduğu yerde.
#[test]
fn ed50_lands_where_proj_says() {
    let truth: Value = serde_json::from_str(&std::fs::read_to_string(sample("referans/beklenen.json")).unwrap()).unwrap();
    let w = Work::blank().0;
    let mut r = one("referans/komsu_ed50.dxf");
    r["crs"] = json!(2320);
    let row = &set(&w, &[r])[0];
    assert_eq!((&row["state"], &row["lost"], &row["from"]), (&json!("loaded"), &json!(0), &json!(2320)));
    assert!(row["accuracy"].as_f64().unwrap() > 0.0 && row["method"].as_str().unwrap() != "projection", "{row}");
    let d = shown(&w);
    let want = truth["noktalar"].as_array().unwrap();
    assert_eq!(d.points.xy.len(), want.len());
    let mut worst = 0.0f64;
    for (p, t) in d.points.xy.iter().zip(want) {
        worst = worst.max((p[0] - t[2].as_f64().unwrap()).hypot(p[1] - t[3].as_f64().unwrap()));
    }
    println!("T9.10 en büyük fark {worst:.2e} m");
    assert!(worst < 1e-3);
    // bağlanınca da: çizgi köşeleri tam duyarlıkta
    run(&w, json!({ "do": "bind", "id": 1 }));
    let e = w.editor();
    let parcel = e.on_layers(&[]).into_iter().map(|i| e.entity(i).unwrap()).find(|x| x.kind == Kind::LwPolyline).unwrap();
    assert_eq!(parcel.layer.as_deref(), Some("komsu_ed50$0$PARSEL"));
    let t = pegax_edit::to_track(&parcel).unwrap();
    for (el, q) in t.els.iter().zip(truth["parsel"].as_array().unwrap()) {
        let p = el.at(0.0);
        assert!((p[0] - q[0].as_f64().unwrap()).hypot(p[1] - q[1].as_f64().unwrap()) < 1e-3);
    }
}

/// T9.11: biçimler ve durum.
#[test]
fn formats_and_states() {
    let dir = Dir::new("durum");
    let w = Work::blank().0;
    let file = dir.at("kare.dxf");
    square(&file, 100.0);
    let names = ["sentetik-r2004.dwg", "sentetik-utf8.dxf", "sentetik.ncz", "referans/orto.tif"];
    let mut list: Vec<Value> = names.iter().enumerate().map(|(i, n)| json!({ "id": i + 1, "path": sample(n) })).collect();
    list.push(json!({ "id": 5, "path": file }));
    list.push(json!({ "id": 6, "path": dir.at("yok.dwg") }));
    let rows = set(&w, &list);
    let states: Vec<&str> = rows.iter().map(|r| r["state"].as_str().unwrap()).collect();
    assert_eq!(states, ["loaded", "loaded", "loaded", "loaded", "loaded", "missing"]);
    assert_eq!(run(&w, json!({ "do": "check" })), json!([]));
    // T9.14: diskte değişen söylenir, eskisi durur, istenince yenilenir
    square(&file, 50.0);
    assert_eq!(run(&w, json!({ "do": "check" })), json!([5]));
    let row = &set(&w, &list)[4];
    assert_eq!((&row["state"], &row["box"][2]), (&json!("changed"), &rows[4]["box"][2]));
    let row = run(&w, json!({ "do": "set", "list": list, "crs": 5254, "reload": [5] }))[4].clone();
    assert_eq!(row["state"], "loaded");
    assert_eq!(run(&w, json!({ "do": "check" })), json!([]));
    // silinen dosyanın içeriği ekranda kalır, sonradan gelen kendiliğinden yüklenir
    std::fs::remove_file(&file).unwrap();
    assert_eq!(set(&w, &list)[4]["state"], "missing");
    assert!(shown(&w).layers.iter().any(|l| l.name == "5|SINIR"));
    square(&dir.at("yok.dwg"), 10.0);
    assert_eq!(set(&w, &list)[5]["state"], "loaded");
}

/// T9.12: kırpma; ölçüler kapalı formülle.
#[test]
fn clip_keeps_inside_or_outside() {
    let dir = Dir::new("kirpma");
    let file = dir.at("kare.dxf");
    square(&file, 100.0);
    let w = Work::blank().0;
    let with = |clip: Value, inverse: bool| {
        set(&w, &[json!({ "id": 1, "path": file, "clip": clip, "inverse": inverse })]);
        shown(&w)
    };
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-3, "{a} {b}");
    let whole = with(json!([]), false);
    near(length(&whole, "SINIR"), 400.0);
    near(filled(&whole), 5000.0);
    // sol alt çeyrekten büyük dikdörtgen
    let rect = json!([[-10, -10], [60, -10], [60, 60], [-10, 60]]);
    let (a, b) = (with(rect.clone(), false), with(rect, true));
    near(length(&a, "SINIR"), 120.0);
    near(length(&b, "SINIR"), 280.0);
    near(length(&a, "YOL"), 60.0);
    near(length(&b, "YOL"), 40.0);
    // üçgenin 60 × 60 karedeki parçası: 3600 − 20²/2
    near(filled(&a), 3400.0);
    near(filled(&b), 1600.0);
    assert_eq!((a.texts.len(), b.texts.len(), &a.texts[0].text[..]), (1, 1, "iç"));
    assert_eq!((a.points.xy.len(), b.points.xy.len()), (1, 0));
    // çokgen dolunun içinde: ters kırpma delik bırakır
    let hole = json!([[10, 10], [40, 10], [25, 40]]);
    near(filled(&with(hole.clone(), false)), 450.0);
    near(filled(&with(hole, true)), 4550.0);
    // kırpılan yer yakalanmaz
    let snap = |x: f64| {
        let r = serde_json::from_value(json!({ "cmd": "snaps", "x": x, "y": 0.1, "max": 1.0, "visible": [] })).unwrap();
        w.edit(r).unwrap().as_array().unwrap().iter().any(|s| s["kind"] == "end")
    };
    with(json!([[-10, -10], [60, -10], [60, 60], [-10, 60]]), false);
    assert!(snap(0.0) && !snap(100.0));
    // bağlanan parça sınırda kesilir
    let made = run(&w, json!({ "do": "bind", "id": 1 }));
    assert!(made["added"].as_u64().unwrap() >= 4);
    let e = w.editor();
    let road = e.on_layers(&[]).into_iter().map(|i| e.entity(i).unwrap()).find(|x| x.layer.as_deref() == Some("kare$0$YOL")).unwrap();
    near(road.f[0].max(road.f[3]), 60.0);
}

/// T9.13: katman görünürlüğü projede adıyla durur, referans değişince korunur.
#[test]
fn hidden_layers_survive_a_new_file() {
    let dir = Dir::new("katman");
    let (file, project) = (dir.at("kare.dxf"), dir.at("is.pegax"));
    square(&file, 100.0);
    let w = Work::blank().0;
    let r = json!({ "id": 1, "path": file, "hidden": ["YOL"] });
    set(&w, std::slice::from_ref(&r));
    let state = json!({ "crs": 5254, "visible": [], "terrainOpen": false, "terrain": null, "modules": { "references": [r] } });
    pegax_project::save(&project, &w.origin(), serde_json::from_value(state).unwrap()).unwrap();
    square(&file, 80.0);
    let p = pegax_project::open(&project).unwrap().project;
    let kept = &p.modules.references[0];
    assert_eq!((&kept.hidden[..], kept.relative.as_deref()), (&["YOL".to_owned()][..], Some("kare.dxf")));
    // klasörle birlikte taşınan proje referansını bulur
    let moved = Dir::new("tasinan");
    std::fs::copy(&file, moved.at("kare.dxf")).unwrap();
    std::fs::remove_file(&file).unwrap();
    let list = json!([kept]);
    let rows = run(&w, json!({ "do": "set", "list": list, "crs": 5254, "base": moved.at("is.pegax"), "reload": [1] }));
    assert_eq!((&rows[0]["state"], &rows[0]["file"]), (&json!("loaded"), &json!(moved.at("kare.dxf"))));
}

/// T9.15: bağlama tek adımdır.
#[test]
fn binding_is_one_step() {
    let w = Work::blank().0;
    set(&w, &[one("sentetik-r2004.dwg")]);
    let drawn = w.drawing().entity_count;
    let made = run(&w, json!({ "do": "bind", "id": 1 }));
    assert!(made["added"].as_u64().unwrap() > 10, "{made}");
    assert!(w.editor().doc().layers.iter().any(|l| l.name.starts_with("sentetik-r2004$0$")));
    let undo = |c: &str| w.edit(serde_json::from_value(json!({ "cmd": c })).unwrap()).unwrap();
    undo("undo");
    assert_eq!(w.drawing().entity_count, drawn);
    assert!(!w.editor().doc().layers.iter().any(|l| l.name.starts_with("sentetik-r2004$0$") && !l.more.gone));
    undo("redo");
    assert!(w.drawing().entity_count > drawn);
    assert_eq!(refused(&w, json!({ "do": "bind", "id": 9 })), "ref_none");
}

/// T9.16: görüntünün yeri.
#[test]
fn pictures_find_their_place() {
    let w = Work::blank().0;
    let near = |c: &Value, want: [[f64; 2]; 3]| {
        for (c, t) in c.as_array().unwrap().iter().zip(want) {
            assert!((c[0].as_f64().unwrap() - t[0]).hypot(c[1].as_f64().unwrap() - t[1]) < 1e-6, "{c} {t:?}");
        }
    };
    let corners = [[486000.0, 4205100.0], [486200.0, 4205100.0], [486000.0, 4205000.0]];
    for f in ["referans/orto.tif", "referans/orto_nokta.tif"] {
        let r = &set(&w, &[one(f)])[0];
        assert_eq!((&r["from"], &r["size"]), (&json!(5254), &json!([400, 200])));
        near(&r["corners"], corners);
    }
    // yer dosyası: sol üst pikselin ortası
    let r = &set(&w, &[one("referans/harita.jpg")])[0];
    let (s, c) = 10f64.to_radians().sin_cos();
    let o = [486000.0 - 0.25 * (c + s), 4205100.0 - 0.25 * (s - c)];
    near(&r["corners"], [o, [o[0] + 200.0 * c, o[1] + 200.0 * s], [o[0] + 100.0 * s, o[1] - 100.0 * c]]);
    // koordinatsız görüntü: önce kendi pikseliyle, sonra dört noktayla; biri 0,2 m yanlış
    let r = json!({ "id": 1, "path": sample("referans/kroki.png"), "place": [1.0, 0.0, 0.0, 0.0, -1.0, 0.0] });
    assert!(set(&w, &[one("referans/kroki.png")])[0]["corners"].is_null());
    set(&w, std::slice::from_ref(&r));
    let to = |x: f64, y: f64| [486000.0 + x / 2.0, 4205100.0 + y / 2.0];
    let mut pairs: Vec<Value> = [[0.0, 0.0], [400.0, 0.0], [400.0, -200.0], [0.0, -200.0]].map(|p| json!([p, to(p[0], p[1])])).to_vec();
    let fit = |pairs: &[Value]| run(&w, json!({ "do": "fit", "id": 1, "pairs": pairs, "affine": false }));
    let f = fit(&pairs[..2]);
    let mut placed = r.clone();
    placed["place"] = f["place"].clone();
    near(&set(&w, &[placed])[0]["corners"], corners);
    assert!(f["s0"].is_null() && (f["scale"][0].as_f64().unwrap() - 0.5).abs() < 1e-12);
    set(&w, &[r]);
    pairs[2][1][0] = json!(486200.2);
    let f = fit(&pairs);
    let worst = f["residuals"].as_array().unwrap().iter().map(|r| r[0].as_f64().unwrap().abs()).fold(0.0, f64::max);
    assert!(worst > 0.05 && worst < 0.2 && f["s0"].as_f64().unwrap() > 0.01, "{f}");
    assert_eq!(refused(&w, json!({ "do": "fit", "id": 1, "pairs": [pairs[0]], "affine": false })), "ref_pairs");
}

/// Referans verilen proje: iliştirilen alt referans gelir, bindirilen gelmez, döngü takılmaz.
#[test]
fn projects_bring_what_is_attached() {
    let dir = Dir::new("proje");
    square(&dir.at("a.dxf"), 100.0);
    square(&dir.at("b.dxf"), 30.0);
    let (w, file) = (Work::blank().0, dir.at("alt.pegax"));
    let refs = json!([
        { "id": 1, "path": dir.at("a.dxf") }, { "id": 2, "path": dir.at("b.dxf"), "overlay": true }, { "id": 3, "path": file }
    ]);
    let state = json!({ "crs": 5254, "visible": [], "terrainOpen": false, "terrain": null, "modules": { "references": refs } });
    pegax_project::save(&file, &w.origin(), serde_json::from_value(state).unwrap()).unwrap();
    assert_eq!(set(&w, &[json!({ "id": 1, "path": file })])[0]["state"], "loaded");
    let names: Vec<String> = shown(&w).layers.iter().map(|l| l.name.clone()).collect();
    assert!(names.contains(&"1|a|SINIR".to_owned()) && !names.iter().any(|n| n.contains("b|")), "{names:?}");
}
