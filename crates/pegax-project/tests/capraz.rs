//! Kesişen işler: nokta kotu değişince yüzey, yol, kazı ve etiket birlikte yenilenir; geri alınca hepsi eskisine döner.

use pegax_model::{Entity, Kind};
use pegax_project::{Task, Work};
use pegax_tin::prism::{volume, Design};
use serde_json::{json, Value};

fn run(w: &Work, module: &str, job: Value) -> Value {
    let task: Task = serde_json::from_value(json!({"module": module, "job": job})).unwrap();
    w.run(task).unwrap_or_else(|e| panic!("{module}: {e:?}"))
}

#[test]
fn a_point_moves_everything() {
    let w = Work::blank().0;
    // eğimsiz zemin, 10 m aralıklı 21 × 11 nokta
    let p = (0..21 * 11).map(|k| [(k % 21) as f64 * 10.0, (k / 21) as f64 * 10.0, 100.0]);
    let list: Vec<Entity> = p
        .map(|p| Entity {
            s: vec![Some(format!("P{}_{}", p[0], p[1])), None],
            layer: Some("ZEMIN".into()),
            ..Entity::new(Kind::Point, p.to_vec(), vec![])
        })
        .collect();
    let made = w.editor().commit(vec![], &list).unwrap();
    let settings: pegax_terrain::Settings = serde_json::from_value(json!({
        "ground": { "kind": "named", "id": 1 }, "quality": true,
        "surfaces": [{ "id": 1, "name": "Zemin", "inputs": [{ "kind": "points", "layer": null }] }],
        "road": { "pis": [{ "x": 10, "y": 50 }, { "x": 190, "y": 50 }], "pvis": [{ "s": 0, "z": 99 }, { "s": 180, "z": 99 }], "lanes": 3.0, "shoulder": 1.0 },
    }))
    .unwrap();
    let dig = json!({ "surface": 1, "stages": [{ "name": "1", "areas": [{ "name": "A", "ring": [[80, 30], [120, 30], [120, 70], [80, 70]], "level": 96, "gap": 0, "slope": 0.5 }] }] });
    let visible = vec![true; 8];
    let state = || {
        let r = w.update_terrain(&settings);
        let road = r.road.as_ref().expect("yol");
        let stage = run(&w, "dig", json!({ "do": "solve", "settings": dig }))["stages"][0].clone();
        let show = json!({ "level": true, "triangle": true });
        let tags = run(
            &w,
            "tags",
            json!({ "do": "seen", "show": show, "seen": [105, 45, 115, 55], "pixel": 0.05, "size": 11, "apart": false, "visible": visible }),
        );
        (w.current_terrain().surface(Some(1)).unwrap(), [road.cut, road.fill], stage["cut"].as_f64().unwrap(), tags)
    };
    let before = state();
    let id = made[5 * 21 + 11];
    run(&w, "points", json!({ "do": "apply", "ids": [id], "steps": [{ "op": "raise", "dz": 1.5 }] }));
    let after = state();
    // nokta, yolun 100 m kesitindedir. Yüzeye eklenen piramit; kazı aynı miktarda büyür
    let more = volume(&after.0, Design::Surface(&before.0), None).cut;
    assert!(more > 1.5 * 200.0 / 3.0 - 1e-6 && more < 1.5 * 400.0 / 3.0 + 1e-6, "{more}");
    assert!((after.2 - before.2 - more).abs() < 0.002 * before.2, "kazı {} → {}, zemin {more}", before.2, after.2);
    assert!(after.1[0] > before.1[0] + 5.0 && after.1[1] <= before.1[1], "yolun kübajı {:?} → {:?}", before.1, after.1);
    let text = |t: &Value| t.to_string();
    assert!(text(&before.3).contains("100.00") && !text(&before.3).contains("101.50"), "{}", before.3);
    assert_eq!(text(&after.3).matches("101.50").count(), 2, "nokta ve üçgen etiketi: {}", after.3);
    // geri alınca dördü de eskisi, yineleyince yenisi
    for (step, want) in [("undo", &before), ("redo", &after)] {
        assert!(if step == "undo" { w.editor().undo() } else { w.editor().redo() });
        let now = state();
        let v = volume(&now.0, Design::Surface(&want.0), None);
        assert!(v.cut.abs() + v.fill.abs() < 1e-9, "{step}: yüzey");
        assert_eq!((&now.1, now.2, text(&now.3)), (&want.1, want.2, text(&want.3)), "{step}");
    }
}
