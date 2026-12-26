//! Artan hacim (T17.03): nokta taşındıkça yenilenen hacim, her adımda baştan hesaplananla bit bit aynıdır.

use pegax_tin::analysis::{volume, Against, Volume, VolumeCells};
use pegax_tin::{surface, Tin};
use std::sync::Arc;

struct Random(u64);
impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
}
fn build(p: &[[f64; 3]]) -> Arc<Tin> {
    Arc::new(Tin::new(surface::build(p, &[], None, 0.0, "z").surface.unwrap().ordered().to_tin().unwrap()))
}
fn bits(v: &Volume) -> [u64; 6] {
    [v.cut, v.fill, v.cut_area, v.fill_area, v.area, v.cell].map(f64::to_bits)
}

#[test]
fn the_same_bits_as_from_scratch() {
    let mut r = Random(7);
    let mut cloud = |n: usize| -> Vec<[f64; 3]> {
        let corners = [[0.0, 0.0], [400.0, 0.0], [400.0, 300.0], [0.0, 300.0]].map(|c| [c[0], c[1], 100.0]);
        corners.into_iter().chain((0..n).map(|_| [400.0 * r.next(), 300.0 * r.next(), 95.0 + 10.0 * r.next()])).collect()
    };
    let (mut ground, mut design) = (cloud(1500), cloud(300));
    let ring = [[30.0, 20.0], [370.0, 60.0], [300.0, 280.0], [90.0, 250.0]];
    const CELLS: usize = 40_000;
    for polygon in [None, Some(&ring[..])] {
        let (mut g, mut d) = (build(&ground), build(&design));
        let mut cells = VolumeCells::new(None, &g, Against::Surface(d.clone()), polygon, CELLS);
        let all = cells.as_ref().unwrap().counted;
        let mut counts = vec![];
        for step in 0..60 {
            let list = if step % 3 == 2 { &mut design } else { &mut ground };
            let k = 4 + (r.next() * (list.len() - 4) as f64) as usize;
            match step % 10 {
                // sayısı değişen yüzeyin arama ızgarası da değişir: hepsi yeniden
                9 => drop(list.remove(k)),
                4 => list[k][2] += 1.5,
                _ => list[k] = [(list[k][0] + 6.0 * r.next()).min(400.0), (list[k][1] + 6.0 * r.next()).min(300.0), 95.0 + 10.0 * r.next()],
            }
            if step % 3 == 2 {
                d = build(&design);
            } else {
                g = build(&ground);
            }
            cells = VolumeCells::new(cells, &g, Against::Surface(d.clone()), polygon, CELLS);
            let c = cells.as_ref().unwrap();
            assert_eq!(bits(&c.volume), bits(&volume(&g, |x, y| d.z_at(x, y), polygon, CELLS)), "{step}");
            counts.push(c.counted);
        }
        counts.sort_unstable();
        let median = counts[counts.len() / 2];
        println!("{all} hücrenin ortanca {median} tanesi yeniden hesaplandı");
        assert!(median * 20 < all, "{counts:?} / {all}");
    }
}
