//! Sekmeler: her çizimin düzenlemesi, geri alması ve kurtarma kopyası ayrıdır.

use pegax_project::tabs::Tabs;
use pegax_project::{State, Work};
use serde_json::json;

fn edit(t: &Tabs, q: serde_json::Value) -> serde_json::Value {
    t.current().unwrap().edit(serde_json::from_value(q).unwrap()).unwrap()
}
fn count(t: &Tabs) -> u64 {
    edit(t, json!({ "cmd": "state" }))["layers"].as_array().unwrap().iter().map(|l| l["count"].as_u64().unwrap()).sum()
}
fn state() -> State {
    serde_json::from_value(json!({ "crs": 5254, "visible": [], "terrainOpen": false, "terrain": null, "modules": {} })).unwrap()
}

#[test]
fn cizimler_birbirine_karismaz() {
    let folder = std::env::temp_dir().join(format!("pegax-sekme-{}", std::process::id()));
    let mut t = Tabs::new(folder.clone());
    assert!(t.current().is_none() && !t.select(1));
    t.put(1, Work::blank().0);
    let line =
        |x: f64| json!({ "cmd": "add", "shapes": [{ "kind": "path", "points": [[x, 0.0, 0.0, 0.0], [x, 5.0, 0.0, 0.0]] }], "layer": "0" });
    edit(&t, line(1.0));
    edit(&t, line(2.0));
    t.put(2, Work::blank().0);
    assert_eq!(count(&t), 0);
    edit(&t, line(3.0));
    // geri alma yalnız geçerli sekmede
    assert!(t.select(1));
    edit(&t, json!({ "cmd": "undo" }));
    assert_eq!(count(&t), 1);
    assert!(t.select(2));
    assert_eq!(count(&t), 1);
    edit(&t, json!({ "cmd": "undo" }));
    assert_eq!(count(&t), 0);
    assert!(t.select(1));
    edit(&t, json!({ "cmd": "redo" }));
    assert_eq!(count(&t), 2);

    // iki sekmenin kopyası ayrı dosyadır; pencere yaşarken öteki sekmeden kurtarılacak iş gibi görünmez
    // art arda yazılan kopyalar aynı milisaniyeye düşebilir
    for tab in [1, 2] {
        let origin = t.get(tab).unwrap().origin();
        t.recovery(tab).lock().unwrap().write(&origin, None, state()).unwrap();
    }
    let list = |t: &mut Tabs, tab| t.recovery(tab).lock().unwrap().list();
    assert_eq!(list(&mut t, 1).iter().map(|f| f.own).collect::<Vec<_>>(), [true]);
    assert_ne!(list(&mut t, 1)[0].id, list(&mut t, 2)[0].id);
    assert!(list(&mut t, 3).is_empty());
    t.recovery(2).lock().unwrap().clear().unwrap();
    t.close(2);
    assert!(!t.select(2) && t.current().is_some());
    // arayüz yeniden yüklenince kalan kopya sahipsizdir
    t.reset();
    assert_eq!(list(&mut t, 1).iter().map(|f| f.own).collect::<Vec<_>>(), [false]);
    drop(t);
    std::fs::remove_dir_all(folder).unwrap();
}
