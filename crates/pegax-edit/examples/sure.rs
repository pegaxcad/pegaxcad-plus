//! Büyük çizimde düzenleme süreleri. Kullanım: `cargo run --release -p pegax-edit --example sure <çizim>`
use pegax_edit::{Editor, Request};
use serde_json::json;
use std::time::Instant;

fn main() {
    for path in std::env::args().skip(1) {
        let doc = pegax_io::read_file(path.as_ref()).expect("çizim okunamadı");
        let t = Instant::now();
        let (mut e, d) = Editor::new(doc);
        println!("{path}: {} nesne, {} parça; açılış {:?}", e.doc().entities.len(), d.segment_count(), t.elapsed());
        let ids: Vec<u32> =
            (0..e.doc().entities.len() as u32).filter(|i| !e.doc().entities.get(*i as usize).is_hidden()).step_by(3).take(3000).collect();
        let v = d.view_box();
        let p = [(v.min[0] + v.max[0]) / 2.0, (v.min[1] + v.max[1]) / 2.0];
        let max = (v.max[0] - v.min[0]) / 200.0;
        let mut run = |name: &str, r: serde_json::Value| {
            let r: Request = serde_json::from_value(r).unwrap();
            let t = Instant::now();
            let ok = e.call(r).is_ok();
            let a = t.elapsed();
            let t = Instant::now();
            let n = e.additions().segment_count();
            println!("  {name}: {a:?} ({ok}), ekran {:?} ({n} parça)", t.elapsed());
        };
        run("ilk yakalama", json!({"cmd": "snap", "x": p[0], "y": p[1], "max": max, "from": null, "visible": []}));
        run("yakalama", json!({"cmd": "snap", "x": p[0], "y": p[1], "max": max, "from": null, "visible": []}));
        run("seçme", json!({"cmd": "pick", "x": p[0], "y": p[1], "max": max, "visible": []}));
        run("bir çizgi", json!({"cmd": "add", "shapes": [{"kind": "path", "points": [[p[0], p[1], 0, 0], [p[0] + 1.0, p[1], 0, 0]]}]}));
        run("taşıma", json!({"cmd": "move", "ids": ids, "d": [1, 1], "copy": false}));
        run("geri alma", json!({"cmd": "undo"}));
    }
}
