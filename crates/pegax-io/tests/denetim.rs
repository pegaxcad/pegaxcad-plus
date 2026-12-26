//! Dosya denetimi: sağlam dosyada iz bırakmaz, bozuk dosyada okunabileni getirir ve eksiğini söyler.

use pegax_model::{Document, Entity, Kind};
use std::path::{Path, PathBuf};

fn testdata() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata")
}
fn bytes(name: &str) -> Vec<u8> {
    std::fs::read(testdata().join(name)).unwrap()
}
fn count(d: &Document) -> usize {
    d.entities.len() + d.block_entities.len()
}

#[test]
fn healthy_files_have_no_damage() {
    let mut n = 0;
    for f in std::fs::read_dir(testdata()).unwrap().flatten().map(|f| f.path()) {
        let Some(ext) = f.extension().map(|e| e.to_ascii_lowercase()) else { continue };
        if ext != "dwg" && ext != "ncz" {
            continue;
        }
        let b = std::fs::read(&f).unwrap();
        let plain = if ext == "dwg" { pegax_dwg::read(&b).ok() } else { pegax_ncz::read(&b).ok() };
        let Some(plain) = plain else { continue };
        let d = if ext == "dwg" { pegax_dwg::recover(&b, true).unwrap() } else { pegax_ncz::recover(&b).unwrap() };
        assert_eq!(count(&d), count(&plain), "{}", f.display());
        // sentetik DWG üreteci sağlama yazmaz; gerçek dosyalarda her nesnenin sağlaması tutar
        if !f.file_name().unwrap().to_string_lossy().starts_with("sentetik-") {
            assert_eq!(d.damage, None, "{}", f.display());
        }
        n += 1;
    }
    assert!(n > 10);
}

/// Sonu kesilen DWG'nin dizini de gitmiştir: nesneler sağlamalarıyla, taranarak bulunur. Nesneler dosyanın başındadır; 2000'de
/// yarısı, 2004+ dosyada (nesne sayfaları baştadır) son yarısı kesilince de kalanlar gelir. İkisi (tablo) sınıf adları olmadan
/// tanınamaz.
#[test]
fn cut_dwg_keeps_its_objects() {
    for (name, parts) in [
        ("sample_AC1014.dwg", &[99, 90][..]),
        ("sample_AC1015.dwg", &[99, 90, 75]),
        ("sample_AC1018.dwg", &[99, 90, 75, 50]),
        ("sample_AC1024.dwg", &[99, 90, 75, 50]),
        ("sample_AC1027.dwg", &[99, 90, 75, 50]),
        ("sample_AC1032.dwg", &[99, 90, 75, 50]),
    ] {
        let b = bytes(name);
        let whole = count(&pegax_io::read(&b).unwrap());
        for part in parts {
            let cut = &b[..b.len() * part / 100];
            let d = pegax_io::read(cut).unwrap_or_else(|e| panic!("{name} %{part}: {e:?}"));
            assert!(count(&d) + 2 >= whole && count(&d) <= whole, "{name} %{part}: {} / {whole}", count(&d));
            assert!(d.damage.is_some_and(|x| x.scanned), "{name} %{part}");
        }
    }
    // hiç nesnesi kalmayan dosya boş çizim diye açılmaz
    assert!(pegax_io::read(&bytes("sample_AC1032.dwg")[..2000]).is_err());
}

/// Kesilen NCZ'de kalan kayıtlar okunur, eksik bayt sayısı başlıktan bilinir.
#[test]
fn cut_ncz_keeps_the_rest() {
    let b = bytes("sentetik.ncz");
    let whole = count(&pegax_io::read(&b).unwrap());
    let mut last = whole;
    for part in [99, 90, 75, 50] {
        let n = b.len() * part / 100;
        let d = pegax_io::read(&b[..n]).unwrap();
        assert!(count(&d) > 0 && count(&d) <= last, "%{part}");
        assert_eq!(d.damage.unwrap().missing, (b.len() - n) as u64);
        last = count(&d);
    }
}

/// Dosyanın ortasındaki tek bozuk bayt: çizim yine açılır; bozulan nesne ya okunamaz ya da sağlamasından bulunur.
#[test]
fn one_flipped_bit_is_found() {
    let good = bytes("sample_AC1015.dwg");
    let whole = count(&pegax_dwg::read(&good).unwrap());
    let (mut hit, mut lost) = (0, 0);
    for k in 1..=40 {
        let mut b = good.clone();
        let at = b.len() / 42 * k;
        b[at] ^= 0x10;
        let d = pegax_dwg::recover(&b, true).unwrap();
        hit += d.damage.is_some_and(|x| x.objects + x.suspect > 0) as usize;
        lost = lost.max(whole - count(&d));
    }
    assert!(hit >= 36, "{hit}/40 bulundu");
    assert!(lost <= 1, "{lost} nesne kayboldu");
}

/// İlk görüntü: nesneler bütün çizimin nesneleridir, çizimin her yanındandır; katmanlar ve bloklar eksiksizdir. Küçük çizimde yoktur.
#[test]
fn first_look_is_a_sample_of_the_drawing() {
    let mut whole = grid(60_000);
    let path = std::env::temp_dir().join(format!("pegax-ilk-{}.dwg", std::process::id()));
    pegax_io::save(&path, &whole).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    whole = pegax_io::read(&bytes).unwrap();
    let some = pegax_dwg::glimpse(&bytes, 2000).unwrap().expect("büyük çizim");
    let n = some.entities.len();
    assert!((1500..2500).contains(&n), "{n}");
    assert_eq!(some.layers.len(), whole.layers.len());
    let places = |d: &Document| -> Vec<[u64; 2]> {
        (0..d.entities.len()).map(|i| d.entities.get(i)).map(|e| [e.f()[0].to_bits(), e.f()[1].to_bits()]).collect()
    };
    let all: std::collections::HashSet<_> = places(&whole).into_iter().collect();
    let mut quarters = [0; 4];
    for p in places(&some) {
        assert!(all.contains(&p));
        let [x, y] = p.map(f64::from_bits);
        quarters[(x > 125.0) as usize * 2 + (y > 300.0) as usize] += 1;
    }
    assert!(quarters.iter().all(|q| *q > n / 6), "{quarters:?}");
    assert!(pegax_dwg::glimpse(&bytes, 20_000).unwrap().is_none());
}
/// 250 × 600'lük ızgarada noktalar (her sütunda 240).
fn grid(n: usize) -> Document {
    let mut d = Document::default();
    d.ensure_layer0();
    for k in 0..n {
        let mut e = Entity::new(Kind::Point, vec![(k / 240) as f64, 2.5 * (k % 240) as f64, 0.0], vec![]);
        e.layer = Some("0".into());
        d.push(&e);
    }
    d
}
