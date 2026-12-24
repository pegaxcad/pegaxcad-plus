//! Katman özellikleri (kilit, kalınlık, çizgi tipi) ve kot yazılarından kot atama; örnek `referans/sentetik_katman.py`.

use pegax_edit::{Fault, Request};
use pegax_project::{Task, Work};
use serde_json::{json, Value};
use std::path::Path;

fn open() -> Work {
    Work::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/katman/katmanlar.dxf")).unwrap().0
}
fn edit(w: &Work, r: Value) -> Result<Value, Fault> {
    w.edit(serde_json::from_value::<Request>(r).unwrap())
}
fn run(w: &Work, job: Value) -> Value {
    w.run(serde_json::from_value::<Task>(json!({ "module": "layers", "job": job })).unwrap()).unwrap()
}
fn row(state: &Value, name: &str) -> Value {
    state["layers"].as_array().unwrap().iter().find(|l| l["name"] == name).unwrap().clone()
}
/// Katmanın nesneleri.
fn ids(w: &Work, name: &str) -> Vec<u32> {
    let e = w.editor();
    let i = e.doc().layers.iter().position(|l| l.name == name).unwrap();
    let only: Vec<bool> = (0..e.doc().layers.len()).map(|k| k == i).collect();
    e.on_layers(&only)
}

#[test]
fn layer_table_and_lock() {
    let w = open();
    let s = edit(&w, json!({ "cmd": "state" })).unwrap();
    let l = row(&s, "YOL_EKSEN");
    assert_eq!((&l["locked"], &l["linetype"], &l["lineweight"]), (&json!(true), &json!("CENTER"), &json!(25)));
    assert_eq!(row(&s, "ESYUKSELTI")["visible"], json!(false));
    let (axis, parcel) = (ids(&w, "YOL_EKSEN"), ids(&w, "PARSEL"));
    // kilitli nesne değişmez; karışık seçimde atlanır; kopyası alınabilir
    for r in [
        json!({ "cmd": "delete", "ids": axis }),
        json!({ "cmd": "move", "ids": axis, "d": [1.0, 0.0], "copy": false }),
        json!({ "cmd": "props", "ids": axis, "color": 1 }),
        json!({ "cmd": "split", "id": axis[0], "x": 421080.0, "y": 4182172.5 }),
    ] {
        assert_eq!(edit(&w, r), Err(Fault::Locked));
    }
    let copy = edit(&w, json!({ "cmd": "move", "ids": axis, "d": [1.0, 0.0], "copy": true })).unwrap();
    assert_eq!(copy["added"].as_array().unwrap().len(), 1);
    let mixed = [&axis[..], &parcel[..1]].concat();
    let r = edit(&w, json!({ "cmd": "move", "ids": mixed, "d": [1.0, 0.0], "copy": false })).unwrap();
    assert_eq!((r["skipped"].as_u64(), r["added"].as_array().unwrap().len()), (Some(1), 1));
    // kilit açılınca silinir; geri alınca kilit döner
    edit(&w, json!({ "cmd": "layer", "name": "YOL_EKSEN", "locked": false })).unwrap();
    edit(&w, json!({ "cmd": "delete", "ids": axis })).unwrap();
    edit(&w, json!({ "cmd": "undo" })).unwrap();
    assert_eq!(row(&edit(&w, json!({ "cmd": "undo" })).unwrap(), "YOL_EKSEN")["locked"], json!(true));
    let of = edit(&w, json!({ "cmd": "layersOf", "ids": [parcel[1], axis[0]] })).unwrap();
    assert_eq!(of.as_array().unwrap().len(), 2);
}

#[test]
fn styles_survive_the_project_and_the_dwg() {
    let w = open();
    let set = |r: Value| edit(&w, r);
    set(json!({ "cmd": "layer", "name": "PARSEL", "lineweight": 70, "linetype": "DASHDOT", "locked": true })).unwrap();
    set(json!({ "cmd": "layer", "name": "YENI", "color": 0xFF0000, "linetype": "DOT" })).unwrap();
    assert_eq!(set(json!({ "cmd": "layer", "name": "PARSEL", "lineweight": 71 })), Err(Fault::Invalid));
    assert_eq!(set(json!({ "cmd": "layer", "name": "PARSEL", "linetype": "YOK" })), Err(Fault::Invalid));
    let check = |s: &Value| {
        let (p, y) = (row(s, "PARSEL"), row(s, "YENI"));
        assert_eq!((&p["lineweight"], &p["linetype"], &p["locked"]), (&json!(70), &json!("DASHDOT"), &json!(true)));
        assert_eq!((&y["linetype"], &y["color"]), (&json!("DOT"), &json!(0xFFFF_0000u32 as i32)));
        assert_eq!(row(s, "YOL_EKSEN")["locked"], json!(true));
    };
    let changes = w.editor().changes();
    let text = serde_json::to_string(&changes).unwrap();
    let again = open();
    again.editor().restore(&serde_json::from_str(&text).unwrap(), true);
    check(&edit(&again, json!({ "cmd": "state" })).unwrap());
    // çizgi tipi ekrana da gelir: kesik çizgi parçalara bölünür
    let segs = |w: &Work| w.drawing().buckets.iter().map(|b| b.segs.len()).sum::<usize>();
    assert!(segs(&w) > segs(&open()) + 20);
    let dir = std::env::temp_dir().join(format!("pegax-katman-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("k.dwg");
    w.save(&path).unwrap();
    check(&edit(&Work::open(path).unwrap().0, json!({ "cmd": "state" })).unwrap());
    std::fs::remove_dir_all(dir).unwrap();
}

/// Kısalan ad, yazıcının gerçekten yazdığıdır.
#[test]
fn names_that_do_not_fit_ncz() {
    let w = open();
    let names = run(&w, json!({ "do": "names" }));
    assert_eq!(names, json!([["COK_UZUN_KATMAN_ADI_ORNEGI", "COK_UZUN_KATMAN_ADI_"]]));
    let path = std::env::temp_dir().join(format!("pegax-ad-{}.ncz", std::process::id()));
    w.save(&path).unwrap();
    let written = Work::open(path.clone()).unwrap().0;
    assert_eq!(ids(&written, "COK_UZUN_KATMAN_ADI_").len(), 1);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn levels_from_texts() {
    let w = open();
    let s = run(&w, json!({ "do": "summary", "layer": "TEMEL_ALAN" }));
    assert_eq!((&s["closed"], &s["flat"], s["area"].as_f64().unwrap().round()), (&json!(49), &json!(49), 49.0 * 120.0));
    let m = run(&w, json!({ "do": "levels", "layer": "TEMEL_ALAN", "prefix": null }));
    // 49 alandaki 73 yazı ve öteki katmandaki üç
    assert_eq!((&m["prefix"], &m["texts"], &m["repeated"], &m["layers"]), (&json!("KK"), &json!(76), &json!(24), &json!(["YAZI"])));
    assert_eq!((m["items"].as_array().unwrap().len(), m["conflicts"].as_array().unwrap().len()), (49, 0));
    let before = w.editor().revision();
    assert_eq!(run(&w, json!({ "do": "setLevels", "layer": "TEMEL_ALAN", "prefix": "KK" })), json!(49));
    let last = *ids(&w, "TEMEL_ALAN").last().unwrap();
    assert!((w.editor().entity(last).unwrap().f[0] - 922.4).abs() < 1e-9);
    assert_eq!(run(&w, json!({ "do": "summary", "layer": "TEMEL_ALAN" }))["flat"], json!(0));
    // ikinci kez: değişen yok
    assert_eq!(run(&w, json!({ "do": "setLevels", "layer": "TEMEL_ALAN", "prefix": "KK" })), json!(0));
    edit(&w, json!({ "cmd": "undo" })).unwrap();
    assert_eq!(w.editor().revision(), before);
    // büyük parsel, içindeki alanların yazısını almaz; çelişen ve yazısız alan söylenir
    let m = run(&w, json!({ "do": "levels", "layer": "PARSEL", "prefix": "kk:" }));
    let n = |k: &str| m[k].as_array().unwrap().len();
    assert_eq!((n("items") + n("conflicts") + n("missing"), n("conflicts")), (4, 1));
}
