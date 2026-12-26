//! Proje şablonu ve standart paketi (şartname Bölüm 12: T12.01, T12.02).

use pegax_edit::Request;
use pegax_project::{package, Modules, Package, Project, State, Task, Work};
use serde_json::{json, Value};
use std::path::PathBuf;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pegax-paket-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn edit(w: &Work, r: Value) -> Value {
    w.edit(serde_json::from_value::<Request>(r.clone()).unwrap()).unwrap_or_else(|e| panic!("{r}: {e:?}"))
}
fn job(w: &Work, job: Value) -> Result<Value, pegax_project::TaskError> {
    w.run(serde_json::from_value::<Task>(json!({ "module": "package", "job": job })).unwrap())
}

fn style(w: &Work, name: &str, s: Value) {
    w.editor().set_layer(name, &serde_json::from_value(s).unwrap()).unwrap();
}

/// Bütün kuralları olan bir proje: çizim ve modüller.
fn office() -> (Work, Modules) {
    let w = Work::blank().0;
    for (name, color, kind, width) in [("YOL_EKSEN", 0xFF0000, "CENTER", 50), ("PARSEL", 0x00FF00, "Continuous", 25)] {
        style(&w, name, json!({"color": color, "linetype": kind, "lineweight": width}));
    }
    let line = json!({"kind": "path", "closed": true, "points": [[0, 0, 0, 0], [1, 0, 0, 0], [1, 1, 0, 0]]});
    let id = edit(&w, json!({"cmd": "add", "shapes": [line], "layer": "PARSEL"}))["added"][0].as_u64().unwrap() as u32;
    w.editor().define_block("FIRMA_KAPAK", [0.0; 2], &[id], true, None).unwrap();
    let mut t = w.editor().tables().clone();
    let dim = pegax_edit::DimStyle { name: "FIRMA-500".into(), ..Default::default() };
    t.dims.push(dim);
    let _ = w.editor().set_tables(t).unwrap();
    let modules = json!({
        "units": {"length": "cm", "area": "da", "volume": "m3", "digits": [1, 3, 0, 2]},
        "angles": {"unit": "degree", "geodetic": true},
        "codeRules": [{"code": "KPK", "block": "FIRMA_KAPAK"}],
        "dataFields": ["MALIK"],
        "queries": [{"name": "Büyük parseller", "text": "tür=parsel", "live": true}],
        "layerFilters": [{"name": "Yol", "text": "YOL_*"}],
        "plot": {"title": "FİRMA A.Ş."},
        "setups": [{"name": "A1 yatay", "paper": "A1"}],
        "sheets": [{"name": "VP-1", "setup": {"name": "A1 yatay", "paper": "A1"}, "ports": [{"frame": [[10, 10], [100, 10], [100, 100]]}]}],
    });
    (w, serde_json::from_value(modules).unwrap())
}

#[test]
fn a_new_project_from_a_template_has_all_of_it() {
    let (w, m) = office();
    let mut p: Package = serde_json::from_value(job(&w, json!({"do": "extract", "name": "Firma", "modules": m})).unwrap()).unwrap();
    p.crs = Some(5256);
    // dosyaya yazılıp okunan aynıdır
    let file = temp("sablon").join("firma.pegaxsablon");
    package::write(&file, &p).unwrap();
    assert_eq!(package::read(&file).unwrap(), p);

    let new = Work::blank().0;
    let r = job(&new, json!({"do": "apply", "package": p, "modules": {}})).unwrap();
    let got: Modules = serde_json::from_value(r["modules"].clone()).unwrap();
    assert_eq!((&got.units, &got.angles, &got.code_rules, &got.data_fields), (&m.units, &m.angles, &m.code_rules, &m.data_fields));
    assert_eq!((&got.queries, &got.layer_filters, &got.plot), (&m.queries, &m.layer_filters, &m.plot));
    assert_eq!((&got.setups, &got.sheets), (&m.setups, &m.sheets));
    assert_eq!(got.package, Some(package::Stamp { name: "Firma".into(), version: 1 }));
    {
        let (a, b) = (w.editor(), new.editor());
        for name in ["YOL_EKSEN", "PARSEL"] {
            let of = |e: &pegax_edit::Editor| {
                let l = &e.doc().layers[e.doc().layer_id(name).unwrap()];
                (l.color, l.linetype.clone(), l.saved.lineweight)
            };
            assert_eq!(of(&a), of(&b), "{name}");
        }
        assert_eq!(a.tables().dims, b.tables().dims);
        assert_eq!(a.block_def("FIRMA_KAPAK"), b.block_def("FIRMA_KAPAK"));
        // çizimin nesnesi şablona girmez
        assert_eq!(b.doc().entities.iter().filter(|e| !e.is_deleted()).count(), 0);
        assert_eq!(b.history().1, 1, "tek adım");
    }
    // tekrar uygulanınca değişen bir şey yoktur
    let again = job(&new, json!({"do": "apply", "package": p, "modules": got, "replace": true})).unwrap();
    assert_eq!(again["applied"], json!({"layers": 0, "styles": 0, "blocks": 0, "queries": 0, "sheets": 0, "settings": 0}));
    // proje dosyasında da durur
    let state = State { crs: 5256, visible: vec![], terrain_open: false, terrain: None, modules: got.clone() };
    let saved = pegax_project::save(&temp("proje").join("a.pegax"), &new.origin(), state).unwrap();
    let back = Project::parse(&std::fs::read(saved).unwrap()).unwrap();
    assert_eq!(back.modules, got);
}

/// Güncelleme: önce ne değişeceği söylenir, sonra tek adımda uygulanır; projenin kendi eklediği kalır.
#[test]
fn an_update_is_shown_then_applied_in_one_step() {
    let (w, m) = office();
    let folder = temp("kitaplik");
    let first: Package = serde_json::from_value(job(&w, json!({"do": "extract", "name": "Firma", "modules": m})).unwrap()).unwrap();
    let store = |p: &Package, was: Value| job(&w, json!({"do": "store", "folder": folder, "group": "company", "package": p, "was": was}));
    assert_eq!(store(&first, Value::Null).unwrap(), 1);
    assert_eq!(store(&first, Value::Null).unwrap_err().code, "package_exists");

    let new = Work::blank().0;
    let mut mine: Modules =
        serde_json::from_value(job(&new, json!({"do": "apply", "package": first, "modules": {}})).unwrap()["modules"].clone()).unwrap();
    mine.queries.push(serde_json::from_value(json!({"name": "Benimki", "text": "tür=nokta"})).unwrap());
    style(&new, "BENIM", json!({"color": 0x123456}));

    let mut second = first.clone();
    let s = second.standard.as_mut().unwrap();
    s.layers.iter_mut().find(|l| l.name == "PARSEL").unwrap().color = Some(0x0000FF);
    s.layers.push(serde_json::from_value(json!({"name": "ADA", "color": 0xFFFFFF})).unwrap());
    second.queries[0].text = "tür=parsel alan>1000".into();
    second.blocks[0].base = [0.5, 0.5];
    assert_eq!(store(&second, json!(["company", "Firma"])).unwrap(), 2, "sürüm kendiliğinden artar");
    let list = job(&w, json!({"do": "list", "folder": folder})).unwrap();
    let kept = list.as_array().unwrap().iter().find(|p| p["group"] == "company").unwrap()["package"].clone();
    assert_eq!(kept["version"], 2);

    let state = |w: &Work| {
        let e = w.editor();
        (e.revision(), e.history().1)
    };
    let (before, steps) = state(&new);
    let ask = json!({"do": "apply", "package": kept, "modules": mine, "replace": true, "attempt": true});
    let plan = job(&new, ask).unwrap();
    assert_eq!(new.editor().revision(), before, "yalnız sorulunca proje değişmez");
    assert!(new.editor().doc().layer_id("ADA").is_none());
    let r = job(&new, json!({"do": "apply", "package": kept, "modules": mine, "replace": true})).unwrap();
    assert_eq!(r["applied"], plan["applied"]);
    assert_eq!((&r["applied"]["layers"], &r["applied"]["blocks"], &r["applied"]["queries"]), (&json!(2), &json!(1), &json!(1)));
    let got: Modules = serde_json::from_value(r["modules"].clone()).unwrap();
    assert_eq!(got.package.unwrap().version, 2);
    assert_eq!(got.queries.iter().map(|q| &q.text[..]).collect::<Vec<_>>(), ["tür=parsel alan>1000", "tür=nokta"]);
    let mut e = new.editor();
    let color = |e: &pegax_edit::Editor, n: &str| e.doc().layer_id(n).map(|k| e.doc().layers[k].color & 0xFF_FFFF);
    assert_eq!((color(&e, "PARSEL"), color(&e, "BENIM"), color(&e, "ADA")), (Some(0x0000FF), Some(0x123456), Some(0xFFFFFF)));
    assert_eq!(e.history().1, steps + 1);
    assert!(e.undo());
    assert_eq!(color(&e, "PARSEL"), Some(0x00FF00));
}

#[test]
fn ready_packages_are_valid_and_bad_files_are_refused() {
    let all = package::ready();
    assert!(all.len() >= 3 && all.iter().all(Package::valid));
    let f = temp("bozuk").join("a.pegaxsablon");
    for text in ["", "{}", r#"{"format":"PegaXCad+ paketi","package":{"name":"","version":1}}"#] {
        std::fs::write(&f, text).unwrap();
        assert_eq!(package::read(&f).unwrap_err().code, "package_file");
    }
}
