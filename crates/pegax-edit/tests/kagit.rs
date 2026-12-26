//! Ölçek bilen boylar: yazı, sembol, ölçü ve etiketin kâğıttaki boyu her ölçekte aynıdır (T11.01'in çekirdeği).

use pegax_edit::{blank, paper_size, Editor, Request};
use pegax_model::{Document, Kind};
use serde_json::{json, Value};

fn ask(e: &mut Editor, v: Value) -> Value {
    let r: Request = serde_json::from_value(v).unwrap();
    e.call(r).unwrap()
}
fn note(e: &mut Editor, job: Value) -> Value {
    ask(e, json!({"cmd": "note", "job": job}))
}
/// Yazıların kâğıttaki boyu, mm; blokların içindekiler de.
fn heights(d: &Document, scale: f64) -> Vec<f64> {
    let draw = pegax_model::tessellate(d, Default::default());
    let mut v: Vec<f64> = draw.texts.iter().map(|t| t.height * 1000.0 / scale).collect();
    v.sort_by(f64::total_cmp);
    v
}

#[test]
fn sizes_follow_the_scale() {
    let mut e = Editor::new(blank()).0;
    note(
        &mut e,
        json!({"op": "line", "p": [0, 0], "height": 2.5, "rot": 30, "text": "ADA 101", "align": [0, 0], "style": null, "layer": null}),
    );
    note(
        &mut e,
        json!({"op": "line", "p": [0, 50], "height": 4, "rot": 0, "text": "sabit", "align": [0, 0], "style": null, "layer": null}),
    );
    let id = 0;
    note(&mut e, json!({"op": "paper", "ids": [id], "on": true}));
    note(&mut e, json!({"op": "dim", "kind": "horizontal", "picks": [{"p": [0, 0]}, {"p": [80, 0]}], "place": [5, 20]}));
    let before = e.revision();
    assert_eq!(heights(e.doc(), 1000.0), [2.5, 2.5, 4.0]);
    for k in [500.0, 2000.0, 1000.0] {
        // ölçekle değişmeyen yazı 4 m kalır
        let mut want = vec![2.5, 2.5, 4000.0 / k];
        want.sort_by(f64::total_cmp);
        let got = e.at_scale(k, |d| heights(d, k));
        assert!(got.iter().zip(&want).all(|(a, b)| (a - b).abs() < 1e-9), "{k}: {got:?}");
        assert!(e.revision() == before && heights(e.doc(), 1000.0) == [2.5, 2.5, 4.0]);
    }
    // çizimin ölçeği kalıcı olarak değişince de tek adımdır
    note(&mut e, json!({"op": "scale", "to": 500}));
    assert_eq!(heights(e.doc(), 500.0), [2.5, 2.5, 8.0]);
    let text = |e: &Editor| {
        let i = (0..e.doc().entities.len()).rfind(|i| {
            let x = e.doc().entities.get(*i);
            x.kind() == Kind::Text && !x.is_deleted() && x.data().iter().any(|d| d.0 == "KAGIT_MM")
        });
        e.entity(i.unwrap() as u32).unwrap()
    };
    let t = text(&e);
    // yerleştiği nokta oynamaz
    assert!(t.f[0] == 0.0 && t.f[1] == 0.0 && paper_size(&t) == Some(2.5));
    assert!(e.undo() && e.revision() == before);
    assert_eq!(heights(e.doc(), 1000.0), [2.5, 2.5, 4.0]);
}
