//! Bozuk dosya: çökme, sonsuz döngü ve ölçüsüz bellek olmamalı; bozuk nesne komşularını götürmemeli.

use std::path::PathBuf;

fn testdata(name: &str) -> Vec<u8> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata").join(name);
    std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

#[test]
fn random_damage_never_panics() {
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut random = move |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    for name in ["r13", "r14", "r2000", "r2004", "r2007", "r2007-ham", "r2010", "r2013", "r2018"] {
        let good = testdata(&format!("sentetik-{name}.dwg"));
        for round in 0..400 {
            let mut b = good.clone();
            for _ in 0..1 + round % 40 {
                let k = 6 + random(b.len() - 6);
                b[k] = random(256) as u8;
            }
            if round % 10 == 0 {
                b.truncate(random(good.len()));
            }
            let _ = pegax_dwg::read(&b);
        }
    }
}

#[test]
fn damaged_object_is_skipped_alone() {
    let good = testdata("sentetik-r2000.dwg");
    let n = pegax_dwg::read(&good).unwrap().entities.len();
    // "h2v1" yazısının uzunluğu geçersiz yapılır: yalnız o nesne düşer
    let mut lost = 0;
    let shifted = |s: &[u8], sh: u32| s.windows(2).map(|w| w[0] << sh | (w[1] as u16 >> (8 - sh)) as u8).collect::<Vec<_>>();
    for sh in 0..8 {
        let view = shifted(&good, sh);
        if let Some(k) = view.windows(4).position(|w| w == b"h2v1") {
            let mut b = good.clone();
            // metinden önceki BS: 01 + uzunluk baytı → 00 + 16 bit (çok uzun)
            let bit = k * 8 + sh as usize - 9;
            b[bit / 8] &= !(1 << (7 - bit % 8));
            lost = n - pegax_dwg::read(&b).unwrap().entities.len();
        }
    }
    assert_eq!(lost, 1);
}
