//! Büyük yüzeyde yolun süresi: `cargo run --release -p pegax-terrain --example yol_suresi [kenar]`
//! (kenar × kenar × 2 üçgen; varsayılan 1000 → 2 milyon). Yol yüzeyi boydan boya geçer.

use pegax_calc::alignment::Pi;
use pegax_calc::road::Road;
use pegax_model::document::{Common, Kind, NameId};
use pegax_model::Document;
use pegax_terrain::{Settings, Source, Terrain};
use std::time::Instant;

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(1000);
    let mut doc = Document::default();
    doc.ensure_layer0();
    let c = Common {
        layer: doc.intern("0"),
        color: 256,
        true_color: None,
        lineweight: None,
        linetype: NameId::NONE,
        linetype_scale: 1.0,
        flags: 0,
        normal: [0.0, 0.0, 1.0],
        elevation: 0.0,
    };
    let p = |i: usize, j: usize| {
        let (x, y) = (i as f64 * 5.0, j as f64 * 5.0);
        [500_000.0 + x, 4_200_000.0 + y, 900.0 + 1e-3 * x + 2e-3 * y + ((i * 7 + j * 13) % 11) as f64 * 0.1]
    };
    for i in 0..n {
        for j in 0..n {
            for t in [[p(i, j), p(i + 1, j), p(i + 1, j + 1)], [p(i, j), p(i + 1, j + 1), p(i, j + 1)]] {
                let e = &mut doc.entities;
                [t[0], t[1], t[2], t[2]].iter().for_each(|q| e.push_fs(q));
                e.push_i(0);
                e.finish(Kind::Face3d, &c, e.len() as u32);
            }
        }
    }
    let t = Terrain::new(&doc, &mut pegax_model::tessellate(&doc, Default::default()));
    let ground = t.choices().iter().find(|c| matches!(c.source, Source::Triangles { .. })).expect("üçgen yok").source;
    let mut s = Settings { ground, ..Default::default() };
    t.update(&s);
    let at = |a: f64, b: f64| Pi { x: 500_000.0 + a * n as f64 * 5.0, y: 4_200_000.0 + b * n as f64 * 5.0, ..Default::default() };
    let pis = vec![at(0.05, 0.05), at(0.3, 0.6), at(0.7, 0.4), at(0.95, 0.95)];
    s.road = Some(Road { pis, ..Default::default() });
    let run = |what: &str, s: &Settings| {
        let start = Instant::now();
        let r = t.update(s).road.expect("yol yok");
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        let ms = start.elapsed().as_secs_f64() * 1e3;
        println!("{what}: {ms:.0} ms ({:.0} m, {} kesit)", r.length, r.sections);
    };
    run("yol", &s);
    s.road.as_mut().expect("yol").pis[1].x += 10.0;
    run("some noktası taşındı", &s);
    s.road.as_mut().expect("yol").station = Some(1000.0);
    run("en kesit seçildi", &s);
    s.road.as_mut().expect("yol").interval = Some(1.0);
    run("1 m aralık", &s);
    let start = Instant::now();
    let bytes = t.scene(None, false).expect("yüzey yok").encode().len();
    println!("üç boyutlu görünüm: {:.0} ms, {} MB", start.elapsed().as_secs_f64() * 1e3, bytes >> 20);
}
