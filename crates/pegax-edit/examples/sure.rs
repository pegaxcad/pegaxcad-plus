//! Büyük çizimde düzenleme, seçme, yakalama ve sorgu süreleri.
//! Kullanım: `cargo run --release -p pegax-edit --example sure <çizim | nesne sayısı>`
use pegax_edit::{blank, Editor, Request};
use pegax_model::{Document, Entity, Kind};
use serde_json::json;
use std::time::Instant;

/// Izgarada parseller, içlerinde adları, noktalar ve kenarlarda çizgiler.
fn city(n: usize) -> Document {
    let mut d = blank();
    for l in ["PARSEL", "PARSEL_NO", "NOKTA", "YOL_KENAR"] {
        d.add_layer(l, 0xFFFF_FFFF);
    }
    let side = (n as f64 / 4.0).sqrt().ceil() as usize;
    for k in 0..n {
        let (i, j) = ((k / 4) % side, (k / 4) / side);
        let (x, y) = (465_000.0 + 50.0 * i as f64, 4_204_000.0 + 50.0 * j as f64);
        let (kind, layer, f, s): (_, _, Vec<f64>, Vec<String>) = match k % 4 {
            0 => (Kind::Line, "YOL_KENAR", vec![x, y, 0.0, x + 20.0 + (k % 97) as f64, y, 0.0], vec![]),
            1 => (Kind::Text, "PARSEL_NO", vec![x + 20.0, y + 20.0, 0.0, 2.0, 0.0, 1.0, 0.0, x, y], vec![format!("{i}/{j}")]),
            2 => (Kind::Point, "NOKTA", vec![x + 10.0, y + 10.0, 900.0 + (k % 501) as f64 / 10.0], vec![k.to_string(), "AĞAÇ".into()]),
            _ => (Kind::LwPolyline, "PARSEL", vec![0.0, x, y, 0.0, x + 40.0, y, 0.0, x + 40.0, y + 40.0, 0.0, x, y + 40.0, 0.0], vec![]),
        };
        let i = match kind {
            Kind::Text => vec![0, 0, 0, -1, 0],
            Kind::LwPolyline => vec![1],
            _ => vec![],
        };
        let mut e = Entity::new(kind, f, i);
        (e.layer, e.s) = (Some(layer.into()), s.into_iter().map(Some).collect());
        d.push(&e);
    }
    d
}

fn main() {
    for path in std::env::args().skip(1) {
        let doc = path.parse().map_or_else(|_| pegax_io::read_file(path.as_ref()).expect("çizim okunamadı"), city);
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
        let b = |k: f64| [[p[0] - k * max, p[1] - k * max], [p[0] + k * max, p[1] + k * max]];
        let ring = |k: f64| json!({"kind": "circle", "c": p, "r": k * max});
        run(
            "tıklama adayları",
            json!({"cmd": "choose", "x": p[0], "y": p[1], "max": max / 100.0, "pixel": max / 600.0, "visible": [], "areas": ["PARSEL"]}),
        );
        run(
            "bütün türlerle yakalama",
            json!({"cmd": "snaps", "x": p[0], "y": p[1], "max": max / 100.0, "from": p, "visible": [], "kinds": ["end", "mid", "center", "node", "quadrant", "intersection", "apparent", "perpendicular", "tangent", "insertion", "centroid", "corner", "nearest"]}),
        );
        run("pencere (çizimin dörtte biri)", json!({"cmd": "window", "a": b(50.0)[0], "b": b(50.0)[1], "crossing": true, "visible": []}));
        run("çit, kesen", json!({"cmd": "fenced", "fence": ring(50.0), "mode": "crossing", "visible": []}));
        run("tümünü seç", json!({"cmd": "all", "visible": []}));
        for q in [
            "tür = nokta ve kot arasında 920 925",
            "katman = YOL_KENAR ve uzunluk > 50",
            "katman = PARSEL ve alan > 1500 ve kapalı",
            "no ile başlar 12 veya yazı içerir 7/7",
            "tür = nokta ve içinde(parsel 100/100)",
            "tür = nokta ve uzaklık(nokta 402) < 100",
            "açık poligon",
            "çift nesne",
            "etiketsiz",
            "kesişir(katman PARSEL)",
        ] {
            run(q, json!({"cmd": "ask", "text": q, "visible": []}));
        }
        run("taşıma", json!({"cmd": "move", "ids": ids, "d": [1, 1], "copy": false}));
        run("geri alma", json!({"cmd": "undo"}));
    }
}
