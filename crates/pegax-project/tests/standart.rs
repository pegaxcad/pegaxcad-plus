//! Katman standardı, ad sınırları ve paftada katman özellikleri (şartname Bölüm 8).

use pegax_edit::Request;
use pegax_project::{Task, Work};
use serde_json::{json, Value};
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pegax-standart-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn edit(w: &Work, r: Value) -> Value {
    w.edit(serde_json::from_value::<Request>(r.clone()).unwrap()).unwrap_or_else(|e| panic!("{r}: {e:?}"))
}
fn job(w: &Work, job: Value) -> Result<Value, pegax_project::TaskError> {
    w.run(serde_json::from_value::<Task>(json!({ "module": "layers", "job": job })).unwrap())
}
fn line(w: &Work, layer: &str, y: f64) -> u32 {
    let shape = json!({"kind": "path", "closed": false, "points": [[0, y, 0, 0], [10, y, 0, 0]]});
    edit(w, json!({"cmd": "add", "shapes": [shape], "layer": layer}))["added"][0].as_u64().unwrap() as u32
}
fn names(state: &Value) -> Vec<&str> {
    state["layers"].as_array().unwrap().iter().filter(|l| l["gone"] != true).map(|l| l["name"].as_str().unwrap()).collect()
}

/// T8.10, T8.11: uymayanlar bulunur, düzeltme tek adımdır ve geri alınır.
#[test]
fn a_drawing_meets_its_standard() {
    let w = Work::blank().0;
    let list = job(&w, json!({"do": "library", "job": {"do": "list", "folder": temp("yok")}})).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 3);
    let mut standard = list[0]["standard"].clone();
    line(&w, "eksen", 0.0);
    line(&w, "Yol Kenarı", 1.0);
    line(&w, "platform-dış", 2.0);
    line(&w, "BİLİNMEYEN", 3.0);
    line(&w, "NOKTA_5", 4.0);
    let text = json!({"kind": "text", "p": [0, 0, 0], "height": 1, "rot": 0, "text": "a", "align": [0, 0]});
    let made = edit(&w, json!({"cmd": "add", "shapes": [text], "layer": "YOL_EKSEN"}));
    let text = made["added"][0].clone();
    let own = line(&w, "YOL_SEV", 5.0);
    let own = edit(&w, json!({"cmd": "props", "ids": [own], "color": 1}))["added"][0].clone();
    let odd = |r: &Value| -> Vec<(String, Value)> {
        r["layers"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|l| l["unknown"] == true)
            .map(|l| (l["name"].as_str().unwrap().into(), l["to"].clone()))
            .collect()
    };
    let before = edit(&w, json!({"cmd": "state"}));
    let r = job(&w, json!({"do": "check", "standard": standard})).unwrap();
    assert_eq!(
        odd(&r),
        [
            ("eksen".to_string(), json!("YOL_EKSEN")),
            ("Yol Kenarı".into(), json!("YOL_KENAR")),
            ("platform-dış".into(), json!("YOL_KENAR")),
            ("BİLİNMEYEN".into(), Value::Null)
        ]
    );
    assert_eq!((&r["own"], &r["kind"], &r["ids"]), (&json!(1), &json!(1), &json!([text, own])));
    let left = job(&w, json!({"do": "conform", "standard": standard})).unwrap();
    assert_eq!((odd(&left), &left["own"], &left["kind"]), (vec![("BİLİNMEYEN".to_string(), Value::Null)], &json!(0), &json!(1)));
    assert_eq!(left["layers"].as_array().unwrap().len(), 1);
    let now = edit(&w, json!({"cmd": "state"}));
    let row = now["layers"].as_array().unwrap().iter().find(|l| l["name"] == "YOL_EKSEN" && l["gone"] != true).unwrap().clone();
    assert_eq!((&row["count"], &row["linetype"], &row["lineweight"]), (&json!(2), &json!("CENTER"), &json!(35)));
    assert!(!names(&now).contains(&"platform-dış"));
    // tek adım
    edit(&w, json!({"cmd": "undo"}));
    let back = edit(&w, json!({"cmd": "state"}));
    assert_eq!((names(&back), &back["revision"]), (names(&before), &before["revision"]));
    // yalnız istenen katman
    let left = job(&w, json!({"do": "conform", "standard": standard, "only": ["eksen"]})).unwrap();
    assert_eq!(odd(&left).len(), 3);
    // çizimden paket kendine uyar
    let mine = job(&w, json!({"do": "extract", "name": "Bizim"})).unwrap();
    let r = job(&w, json!({"do": "check", "standard": mine})).unwrap();
    assert_eq!((r["layers"].as_array().unwrap().len(), &r["ids"]), (0, &json!([])));
    // kitaplık: ad değişince eskisi kalmaz, başkasının üstüne yazılmaz
    let folder = temp("kitaplik");
    let store = |s: &Value, was: Value| {
        job(&w, json!({"do": "library", "job": {"do": "store", "folder": folder, "group": "client", "standard": s, "was": was}}))
    };
    store(&mine, Value::Null).unwrap();
    assert_eq!(store(&mine, Value::Null).unwrap_err().code, "standard_exists");
    standard["name"] = json!("Müşteri A/B");
    store(&standard, json!(["client", "Bizim"])).unwrap();
    let list = job(&w, json!({"do": "library", "job": {"do": "list", "folder": folder}})).unwrap();
    assert_eq!((list.as_array().unwrap().len(), &list[3]["group"], &list[3]["standard"]), (4, &json!("client"), &standard));
    std::fs::remove_dir_all(folder).unwrap();
}

/// T8.12: NCZ'de 20 karakter, DWG'de yasak karakter kayıttan önce söylenir.
#[test]
fn names_that_would_change() {
    let w = Work::blank().0;
    line(&w, "YOL_KAMULASTIRMA_SINIRI_2", 0.0);
    let ncz = job(&w, json!({"do": "names"})).unwrap();
    assert_eq!(ncz, json!([["YOL_KAMULASTIRMA_SINIRI_2", "YOL_KAMULASTIRMA_SIN"]]));
    assert_eq!(job(&w, json!({"do": "names", "dwg": true})).unwrap(), json!([]));
    assert!(w.edit(serde_json::from_value(json!({"cmd": "layer", "name": "A,B"})).unwrap()).is_ok());
    assert_eq!(job(&w, json!({"do": "names", "dwg": true})).unwrap(), json!([["A,B", "A_B"]]));
}
