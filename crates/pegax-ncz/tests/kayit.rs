//! NCZ yazıp geri okuma ve bozuk girdi.

use pegax_model::{Document, Kind};
use pegax_ncz::write::{write, z32, Error, Summary};
use std::io::Cursor;
use std::path::PathBuf;

fn save(doc: &Document) -> (Vec<u8>, Summary) {
    let mut out = Cursor::new(vec![]);
    let s = write(doc, &mut out).unwrap();
    (out.into_inner(), s)
}
fn dxf(entities: &str) -> Document {
    pegax_dxf::read(format!("0\nSECTION\n2\nENTITIES\n{}\n0\nENDSEC\n0\nEOF\n", entities.trim()).as_bytes()).unwrap()
}
fn testdata() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata");
    std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_file()).collect()
}
/// "a b c" → DXF satırları.
fn rec(s: &str) -> String {
    s.split(' ').map(|p| p.replace('_', " ")).collect::<Vec<_>>().join("\n") + "\n"
}

#[test]
fn every_type_survives() {
    let text = [
        "0 POINT 8 KOT 10 434000.123 20 4188000.456 30 812.35",
        "0 LINE 8 YOL 62 1 10 1 20 2 30 3.1 11 4 21 5 31 6",
        "0 CIRCLE 8 YOL 10 1 20 2 40 2.5",
        "0 ARC 8 YOL 10 1 20 2 40 2.5 50 350 51 20",
        "0 LWPOLYLINE 8 YOL 70 1 38 12.3 10 0 20 0 10 5 20 0 10 5 20 5",
        "0 TEXT 8 YAZI 10 1 20 2 40 1.5 50 90 1 İĞŞ_ı",
        "0 3DFACE 8 YOL 10 0 20 0 30 1 11 1 21 0 31 2 12 1 22 1 32 3 13 0 23 1 33 4",
        "0 HATCH 8 YOL 2 SOLID 70 1 91 1 92 2 72 0 73 1 93 4 10 0 20 0 10 9 20 0 10 9 20 9 10 0 20 9 98 0",
    ]
    .map(rec)
    .concat();
    let (b, s) = save(&dxf(&text));
    assert_eq!(s, Summary { written: 8, ..Summary::default() });
    let d = pegax_ncz::read(&b).unwrap();
    assert_eq!(d.unread, 0);
    let all: Vec<_> = d.entities.iter().collect();
    let kinds: Vec<Kind> = all.iter().map(|e| e.kind()).collect();
    use Kind::*;
    assert_eq!(kinds, [Point, Line, Circle, Arc, LwPolyline, Text, Face3d, Face3d, Hatch, LwPolyline][..kinds.len()]);
    let layer = |k: usize| d.name(all[k].layer()).unwrap();
    assert_eq!([layer(0), layer(1), layer(5)], ["KOT", "YOL", "YAZI"]);
    assert_eq!(all[1].color(), 1);
    let near = |k: usize, at: usize, want: &[f64]| {
        let f = &all[k].f()[at..at + want.len()];
        assert!(f.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-9), "{k}: {f:?} ≠ {want:?}");
    };
    // koordinat double, kot float32
    near(0, 0, &[434000.123, 4188000.456, z32(812.35)]);
    near(1, 0, &[1.0, 2.0, z32(3.1), 4.0, 5.0, 6.0]);
    assert_eq!(all[5].str(0), Some("İĞŞ ı"));
}

const SQUARE: &str = "91 1 92 2 72 0 73 1 93 4 10 0 20 0 10 50 20 0 10 50 20 50 10 0 20 50";

#[test]
fn hatches() {
    let hatch = |head: &str, tail: &str| pegax_ncz::read(&save(&dxf(&rec(&format!("0 HATCH 8 0 {head} {SQUARE} {tail}")))).0).unwrap();
    // gradyan: ilk rengi (mavi) düz dolgu olur
    let d = hatch("62 3 2 SOLID 70 1", "98 0 450 1 453 2 463 0 421 255 463 1 421 65280 470 LINEAR");
    assert_eq!((d.entities.get(0).kind(), d.entities.get(0).color()), (Kind::Hatch, 5));
    // desen: 1 m aralıklı yatay çizgiler; 5 mm aralıkta yalnız sınır
    let lines = |step: &str| format!("0 HATCH 8 0 2 U 70 0 {SQUARE} 75 0 76 0 78 1 53 0 43 0 44 0.25 45 0 46 {step} 79 0 98 0");
    let (b, s) = save(&dxf(&rec(&lines("1"))));
    assert_eq!((pegax_ncz::read(&b).unwrap().entities.len(), s.outlined), (50, 0));
    // iki aile, 15 mm aralık: 6666 çizgi
    let two = lines("0.015").replace("78 1", "78 2").replace(" 79 0 98 0", " 79 0 53 90 43 0.0025 44 0 45 -0.015 46 0 79 0 98 0");
    let (b, s) = save(&dxf(&rec(&two)));
    let d = pegax_ncz::read(&b).unwrap();
    assert_eq!((d.entities.len(), d.entities.get(0).kind(), s.outlined), (1, Kind::LwPolyline, 1));
}

/// Yerleşimin sınır kutusu tanımdan, başlıktaki kutu yerleşimlerden hesaplanır; içteki blok önce yazılır.
#[test]
fn nested_blocks() {
    let text = "0 SECTION 2 BLOCKS 0 BLOCK 2 DIŞ 10 0 20 0 0 INSERT 2 İÇ 10 10 20 0 50 90 0 ENDBLK 0 BLOCK 2 İÇ 10 0 20 0 \
                0 LINE 8 0 10 0 20 0 11 4 21 1 0 ENDBLK 0 ENDSEC 0 SECTION 2 ENTITIES 0 INSERT 2 DIŞ 10 100 20 200 41 2 42 2 0 ENDSEC 0 EOF";
    let (b, s) = save(&pegax_dxf::read(rec(text).as_bytes()).unwrap());
    assert_eq!(s.written, 3);
    // iç: (0..4, 0..1) → 90° dönük (−1..0, 0..4) → +10 → ×2 + (100, 200) = doğu 118..120, kuzey 200..208
    let head: Vec<f64> = (0..4).map(|k| f64::from_le_bytes(b[0x31 + 8 * k..0x39 + 8 * k].try_into().unwrap())).collect();
    assert!(head.iter().zip([200.0, 118.0, 208.0, 120.0]).all(|(a, b)| (a - b).abs() < 1e-9), "{head:?}");
    let d = pegax_ncz::read(&b).unwrap();
    assert!(d.block("İÇ").is_some() && d.block("DIŞ").is_some());
    let e = d.entities.get(0);
    assert_eq!((e.kind(), e.str(0)), (Kind::Insert, Some("DIŞ")));
}

/// Çizgi tipi: okuyucu (hakem gibi) deseni parçalara ayırır; 10 m'de 1 çizgi + 1 boşluk = 5 parça. Çok sık desen düzdür.
#[test]
fn linetypes() {
    let file = |len: &str| {
        let text = "0 SECTION 2 TABLES 0 TABLE 2 LTYPE 0 LTYPE 2 KESIK 70 0 3 Kesik 72 65 73 2 40 2 49 1 49 -1 0 ENDTAB 0 ENDSEC \
                    0 SECTION 2 ENTITIES 0 LINE 8 0 6 KESIK 10 0 20 0 11 BOY 21 0 0 ENDSEC 0 EOF";
        let (b, _) = save(&pegax_dxf::read(rec(&text.replace("BOY", len)).as_bytes()).unwrap());
        pegax_ncz::read(&b).unwrap()
    };
    let d = file("10");
    let x: Vec<_> = d.entities.iter().map(|e| (e.f()[0], e.f()[3])).collect();
    assert_eq!(x, [(0.0, 1.0), (2.0, 3.0), (4.0, 5.0), (6.0, 7.0), (8.0, 9.0)]);
    assert_eq!((file("3900").entities.len(), file("4100").entities.len()), (1950, 1));
}

/// Saha bulgusu: köşe kotu float32'ye yuvarlanmış double'dır.
#[test]
fn vertex_elevations_are_rounded_to_f32() {
    let (b, _) = save(&dxf(&rec("0 LWPOLYLINE 8 0 38 812.35 10 1.1 20 2.2 10 5 20 6")));
    let find = |v: f64| b.windows(8).filter(|w| **w == v.to_le_bytes()).count();
    assert_eq!((find(812.35f32 as f64), find(812.35)), (2, 0));
}

#[test]
fn layers_that_do_not_fit() {
    let line = |k: usize| rec(&format!("0 LINE 8 {k}_uzun_bir_katman_adı 10 0 20 0 11 1 21 {k}"));
    let many = |n: usize| dxf(&(0..n).map(line).collect::<String>());
    let (b, _) = save(&many(254));
    assert_eq!(pegax_ncz::read(&b).unwrap().entities.len(), 254);
    assert!(matches!(write(&many(300), &mut Cursor::new(vec![])), Err(Error::TooManyLayers(300))));
    // 20 bayta kısalınca çakışan adlar ayrı kalır
    let same = |k: usize| rec(&format!("0 LINE 8 ÇOK_UZUN_KATMAN_ADI_{k} 10 0 20 0 11 1 21 {k}"));
    let d = pegax_ncz::read(&save(&dxf(&(1..5).map(same).collect::<String>())).0).unwrap();
    let names: std::collections::HashSet<_> = d.entities.iter().map(|e| d.name(e.layer()).unwrap().to_owned()).collect();
    assert_eq!(names.len(), 4, "{names:?}");
}

#[test]
fn layer_color_and_visibility() {
    let text = "0 SECTION 2 TABLES 0 TABLE 2 LAYER 0 LAYER 2 AÇIK 70 0 62 1 0 LAYER 2 KAPALI 70 0 62 -5 0 ENDTAB 0 ENDSEC 0 EOF";
    let (b, _) = save(&pegax_dxf::read(rec(text).as_bytes()).unwrap());
    let d = pegax_ncz::read(&b).unwrap();
    let find = |n: &str| d.layers.iter().find(|l| l.name == n).unwrap();
    let argb = pegax_model::color::aci;
    assert_eq!((find("AÇIK").visible, find("AÇIK").color), (true, argb(1)));
    assert_eq!((find("KAPALI").visible, find("KAPALI").color), (false, argb(5)));
}

/// Netcad kapalı alanda ilk köşeyi sonda yineler: 3 köşe, 4 kayıt.
#[test]
fn closed_areas_repeat_the_first_vertex() {
    let (b, _) = save(&dxf(&rec("0 LWPOLYLINE 8 0 70 1 10 1 20 2 10 5 20 6 10 7 20 1")));
    let head = [&[0x15][..], &(108 + 4 * 24u32).to_le_bytes(), &[7, 7]].concat();
    assert_eq!(b.windows(head.len()).filter(|w| **w == head[..]).count(), 1);
}

/// Yazılan dosya yeniden okunup yazıldığında değişmez; çizimin sınırları korunur.
#[test]
fn drawings_round_trip() {
    let files = testdata();
    assert!(files.len() > 10);
    std::thread::scope(|s| {
        for part in files.chunks(files.len().div_ceil(4)) {
            s.spawn(move || part.iter().for_each(|p| round_trip(p)));
        }
    });
}

fn round_trip(path: &std::path::Path) {
    let name = path.file_name().unwrap().to_string_lossy().into_owned();
    let bytes = std::fs::read(path).unwrap();
    let doc = if pegax_ncz::is_ncz(&bytes) {
        pegax_ncz::read(&bytes).unwrap()
    } else if bytes.starts_with(b"AC10") {
        pegax_dwg::read(&bytes).unwrap()
    } else if pegax_landxml::is_landxml(&bytes) {
        pegax_landxml::read(&bytes).unwrap().document()
    } else {
        pegax_dxf::read(&bytes).unwrap()
    };
    if name.contains("SARAYK") {
        // 295 katman kullanan gerçek proje: katmanlar sessizce birleştirilmez
        assert!(matches!(write(&doc, &mut Cursor::new(vec![])), Err(Error::TooManyLayers(295))));
        return;
    }
    let (first, s) = save(&doc);
    let one = pegax_ncz::read(&first).unwrap();
    assert_eq!(one.unread, 0, "{name}");
    assert!(one.entities.len() >= s.written.min(1), "{name}");
    let second = save(&one).0;
    let two = pegax_ncz::read(&second).unwrap();
    let third = save(&two).0;
    // yazı kutusunda açının derece ↔ radyan dönüşünden son bit oynayabilir
    let bytes_off = second.iter().zip(&third).filter(|(a, b)| a != b).count();
    assert!(second.len() == third.len() && bytes_off < 50, "{name}: {bytes_off} bayt farklı");
    assert_eq!((two.entities.len(), two.block_entities.len()), (one.entities.len(), one.block_entities.len()), "{name}");
    // dosya, çizimle orantılı kalır: örneklerin en büyüğü (E_TİPİ, 459 bin parça) 29 MB
    assert!(first.len() < 30_000_000, "{name}: {} bayt", first.len());
}

/// Bozuk dosya hata verir ya da kısmen okunur; çökmez, sonsuz döngüye girmez.
#[test]
fn damaged_files_do_not_panic() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata");
    let good = std::fs::read(dir.join("Ucgen_Model.NCZ")).unwrap();
    let mixed = std::fs::read(dir.join("sentetik.ncz")).unwrap();
    assert_eq!(pegax_ncz::read(&good[..good.len() - 1]).err(), Some(pegax_ncz::Error::Truncated));
    assert_eq!(pegax_ncz::read(b"AC1015").err(), Some(pegax_ncz::Error::NotNcz));
    let sized = |mut b: Vec<u8>| {
        let n = b.len() as u32;
        if n >= 9 {
            b[5..9].copy_from_slice(&n.to_le_bytes());
        }
        b
    };
    let mut seed = 7u64;
    let mut next = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    // çizgi tipi, tabaka, blok ve nesne bölümleri; küçük resim atlanır
    let from = 0xB200;
    for src in [&good, &mixed] {
        for _ in 0..60 {
            let _ = pegax_ncz::read(&sized(src[..next(src.len())].to_vec()));
            let mut b = src[..src.len().min(from + 60_000)].to_vec();
            for _ in 0..12 {
                let at = if next(4) == 0 { 9 + next(100) } else { from + next(b.len() - from) };
                b[at] = [0, 0xFF, 0x7F, next(256) as u8][next(4)];
            }
            let _ = pegax_ncz::read(&sized(b));
        }
    }
}

#[test]
fn empty_drawing() {
    let (b, s) = save(&Document::default());
    assert_eq!(s, Summary::default());
    assert_eq!(pegax_ncz::read(&b).unwrap().entities.len(), 0);
}
