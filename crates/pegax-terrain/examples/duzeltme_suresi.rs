//! Büyük yüzeyde düzeltme süresi: `cargo run --release -p pegax-terrain --example duzeltme_suresi [kenar]`
//! (kenar × kenar × 2 üçgen; varsayılan 1000 → 2 milyon).

use pegax_model::document::{Common, Kind, NameId};
use pegax_model::Document;
use pegax_terrain::{Edit, Settings, Source, SourceEdit, Terrain, Tool};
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
    let mut s = Settings { ground, interval: Some(5.0), ..Default::default() };
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    let start = Instant::now();
    let r = t.update(&s);
    println!("{} üçgen; ilk hesap {:.0} ms", r.surface.expect("yüzey yok").triangles, ms(start));
    let q = p(n / 2, n / 2);
    for (k, tool) in [Tool::Flip, Tool::RemoveVertex, Tool::SetZ, Tool::RemoveTriangle].into_iter().enumerate() {
        let start = Instant::now();
        let e = t.pick(tool, q[0] + 50.0 * k as f64 + 1.0, q[1] + 1.0, 10.0).expect("eleman yok");
        let find = ms(start);
        let z = (tool == Tool::SetZ).then_some(e.z + 1.0);
        s.edits.push(SourceEdit { source: ground, edit: Edit { tool, x: e.x, y: e.y, z } });
        let start = Instant::now();
        let r = t.update(&s);
        assert!(r.skipped_edits.is_empty());
        println!("{tool:?}: arama {find:.2} ms, düzeltme ve bağlı hesaplar {:.0} ms", ms(start));
    }
    s.edits.pop();
    let start = Instant::now();
    t.update(&s);
    println!("geri alma: {:.0} ms", ms(start));
}
