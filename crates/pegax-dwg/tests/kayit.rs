//! Kaydetme: yazılan DWG R2000 geri okunduğunda çizim aynı kalmalı; hiçbir girdi yazıcıyı düşürmemeli.
//! Bayt bayt doğruluk hakemle (`diff-test.sh`) sınanır.

use pegax_dwg::write::{write, Stamp, Summary};
use pegax_model::{Document, Kind};

fn save(doc: &Document) -> (Summary, Document) {
    let mut out = vec![];
    let s = write(doc, &Stamp::now(), &mut out).unwrap();
    (s, pegax_dwg::read(&out).unwrap())
}

/// "0 LINE 8 YOL …" → DXF grupları.
fn dxf(tables: &str, blocks: &str, entities: &str) -> Document {
    let groups = |s: &str| s.split_whitespace().map(|w| w.replace('_', " ") + "\n").collect::<String>();
    let section = |n: &str, s: &str| format!("0\nSECTION\n2\n{n}\n{}0\nENDSEC\n", groups(s));
    let text = section("TABLES", tables) + &section("BLOCKS", blocks) + &section("ENTITIES", entities) + "0\nEOF\n";
    pegax_dxf::read(text.as_bytes()).unwrap()
}

#[test]
fn geometry_and_properties_survive() {
    let doc = dxf(
        "0 LTYPE 2 KESİK 3 kesik_çizgi 40 1.5 49 1 49 -0.5 \
         0 STYLE 2 Başlık 3 arial.ttf 41 0.8 50 15 \
         0 LAYER 2 ŞEV 62 1 70 0 6 KESİK 370 50 0 LAYER 2 kapalı 62 -3 70 0",
        "0 BLOCK 2 AĞAÇ 10 1 20 2 0 CIRCLE 8 0 10 1 20 2 40 0.5 0 ENDBLK",
        "0 LINE 8 ŞEV 10 434000.123456789 20 4188000.987654321 30 812.345 11 434100 21 4188100 31 0 370 30 48 2 6 KESİK \
         0 LWPOLYLINE 8 0 90 3 70 1 43 0.25 38 5.5 10 0 20 0 42 0.4142 10 10 20 0 10 10 20 10 \
         0 POLYLINE 8 0 70 8 0 VERTEX 10 0 20 0 30 1 70 32 0 VERTEX 10 5 20 0 30 2 70 32 0 SEQEND \
         0 INSERT 8 kapalı 2 AĞAÇ 66 1 10 100 20 200 30 7 41 2 42 -3 50 30 0 ATTRIB 8 0 10 101 20 201 40 1 1 çınar_Ω 2 TÜR 70 0 0 SEQEND \
         0 TEXT 8 0 10 1 20 2 11 3 21 4 72 1 73 2 40 2.5 50 45 7 Başlık 1 İ\u{11E}ne \
         0 MTEXT 8 0 10 1 20 2 40 2 41 30 71 5 1 {\\C1;bir}\\Piki \
         0 ARC 8 0 10 0 20 0 40 3 50 350 51 10",
    );
    let (s, back) = save(&doc);
    assert_eq!(s, Summary { written: 8, dropped: 0 }); // 7 nesne + blok içindeki daire; öznitelik yerleşimin parçasıdır
    let e: Vec<_> = back.entities.iter().collect();
    let kinds: Vec<_> = e.iter().map(|e| e.kind()).collect();
    use Kind::*;
    assert_eq!(kinds, [Line, LwPolyline, Polyline, Insert, Text, Text, MText, Arc]);

    assert_eq!(e[0].f(), [434000.123456789, 4188000.987654321, 812.345, 434100.0, 4188100.0, 0.0]);
    assert_eq!((back.name(e[0].layer()), e[0].lineweight(), e[0].linetype_scale()), (Some("ŞEV"), Some(30), 2.0));
    assert_eq!(back.name(e[0].linetype()), Some("KESİK"));
    assert_eq!((e[1].f(), e[1].width()), (&[0.0, 0.0, 0.0, 0.4142, 10.0, 0.0, 0.0, 10.0, 10.0, 0.0][..], 0.25));
    assert_eq!(e[2].f(), [0.0, 0.0, 1.0, 0.0, 5.0, 0.0, 2.0, 0.0]);
    assert_eq!((e[3].str(0), &e[3].f()[..2], &e[3].f()[3..5]), (Some("AĞAÇ"), &[100.0, 200.0][..], &[2.0, -3.0][..]));
    assert!((e[3].f()[6] - 30.0).abs() < 1e-12);
    // yazı kodlaması: kod sayfasında olmayan harf \U+ kaçışıyla gidip gelir
    assert_eq!((e[4].str(0), e[4].tag().and_then(|t| back.name(t))), (Some("çınar Ω"), Some("TÜR")));
    assert_eq!(
        (e[5].str(0), &e[5].f()[7..9], back.name(pegax_model::NameId(e[5].ints()[3] as u32))),
        (Some("İĞne"), &[3.0, 4.0][..], Some("Başlık"))
    );
    assert_eq!((e[6].str(0), e[6].f()[5], e[6].ints()[0]), (Some("{\\C1;bir}\\Piki"), 30.0, 5));

    let l = |n: &str| back.layers.iter().find(|l| l.name == n).unwrap().saved;
    assert_eq!((l("ŞEV").lineweight, l("ŞEV").color, l("kapalı").visible), (50, doc.layers[0].color, false));
    let st = back.styles.iter().find(|s| s.name == "Başlık").unwrap();
    assert_eq!((st.font.as_str(), st.width), ("arial.ttf", 0.8));
    let lt = back.line_type_records.iter().find(|l| l.name == "KESİK").unwrap();
    assert_eq!((lt.total, &lt.dashes[..], lt.description.as_str()), (1.5, &[1.0, -0.5][..], "kesik çizgi"));
    // blok içeriği taban noktasına kaydırılır
    let b = back.block("AĞAÇ").unwrap();
    assert_eq!((b.base, &back.block_entities.get(b.entities.start as usize).f()[..2]), ([0.0, 0.0], &[0.0, 0.0][..]));
}

/// Hakemin okuyucusu düz nesnelerin kotunu atar; atılsaydı DWG'den DWG'ye kaydedilen eş yükselti eğrileri kotsuz kalırdı.
#[test]
fn elevations_survive_every_save() {
    let doc = dxf(
        "",
        "0 BLOCK 2 B 10 0 20 0 0 POINT 8 0 10 0 20 0 0 ENDBLK",
        "0 LWPOLYLINE 8 0 90 3 70 0 38 812.35 10 0 20 0 10 5 20 0 10 9 20 4 0 CIRCLE 8 0 10 1 20 2 30 100.1 40 3 \
         0 ARC 8 0 10 1 20 2 30 -4.5 40 3 50 0 51 90 0 TEXT 8 0 10 1 20 2 30 77.7 40 1 1 kot 72 1 11 5 21 2 31 77.7 \
         0 MTEXT 8 0 10 1 20 2 30 66.6 40 1 1 kot 0 INSERT 8 0 2 B 10 1 20 2 30 55.5 0 LWPOLYLINE 8 0 90 2 70 0 10 0 20 0 10 5 20 0",
    );
    let (_, once) = save(&doc);
    let (_, twice) = save(&once);
    let z = |d: &Document| d.entities.iter().map(|e| e.elevation()).collect::<Vec<_>>();
    assert_eq!(z(&once), [Some(812.35), Some(100.1), Some(-4.5), Some(77.7), Some(66.6), Some(55.5), None]);
    assert_eq!(z(&twice), z(&once));
}

/// Kaydedilen çizim yeniden kaydedilince değişmez.
#[test]
fn saving_twice_is_stable() {
    let src = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/sentetik-kayit.dxf")).unwrap();
    let (a, once) = save(&pegax_dxf::read(&src).unwrap());
    let (b, twice) = save(&once);
    assert!(a.written > 1000 && b == Summary { written: a.written, dropped: 0 }, "{a:?} {b:?}");
    assert_eq!(once.entities.len(), twice.entities.len());
    for (x, y) in once.entities.iter().zip(twice.entities.iter()) {
        assert_eq!((x.kind(), x.str(0)), (y.kind(), y.str(0)));
        assert!(
            x.f().iter().zip(y.f()).all(|(x, y)| x.is_nan() && y.is_nan() || (x - y).abs() <= 1e-9 * x.abs().max(1.0)),
            "{:?}\n{:?}",
            x.f(),
            y.f()
        );
    }
}

#[test]
fn degenerate_drawings() {
    let (s, back) = save(&Document::default());
    assert_eq!((s.written, back.entities.len()), (0, 0));
    // kendini ve birbirini içeren bloklar, tanımsız blok, sonsuz koordinat, uzun yazı
    let long = "ş".repeat(70_000);
    let doc = dxf(
        "0 LAYER 2 a/b:c* 62 0 70 0",
        "0 BLOCK 2 A 10 0 20 0 0 INSERT 8 0 2 A 10 1 20 1 0 INSERT 8 0 2 B 10 1 20 1 0 ENDBLK 0 BLOCK 2 B 10 0 20 0 0 INSERT 8 0 2 A 10 0 20 0 0 ENDBLK",
        &format!("0 INSERT 8 a/b:c* 2 A 10 5 20 5 0 INSERT 8 0 2 YOK 10 0 20 0 0 LINE 8 0 10 1e999 20 0 11 1 21 1 0 CIRCLE 8 0 10 0 20 0 40 0 0 TEXT 8 0 10 0 20 0 40 1 1 {long}"),
    );
    let (_, back) = save(&doc);
    assert!(back.layers.iter().any(|l| l.name == "a_b_c_"));
    let text = back.entities.iter().find(|e| e.kind() == Kind::Text).unwrap();
    assert_eq!(text.str(0).unwrap().chars().count(), 32_000); // biçimin sınırı
}

/// Bozuk dosyadan okunan belge de kaydedilebilir (sabit tohumlu rastgele bozma).
#[test]
fn damaged_input_never_panics() {
    let mut seed = 1u64;
    let mut rnd = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/");
    for name in ["sentetik-kayit.dxf", "sentetik-r2000.dwg"] {
        let src = std::fs::read(format!("{dir}{name}")).unwrap();
        let mut saved = 0;
        for _ in 0..40 {
            let mut b = src.clone();
            for _ in 0..200 {
                let k = rnd(b.len());
                // DXF'te rakamlar değişir ki yapı dağılmasın
                b[k] = if name.ends_with("dwg") {
                    rnd(256) as u8
                } else if b[k].is_ascii_digit() {
                    b"0123456789-e."[rnd(13)]
                } else {
                    b[k]
                };
            }
            let doc = if name.ends_with("dwg") { pegax_dwg::read(&b).ok() } else { pegax_dxf::read(&b).ok() };
            if let Some(d) = doc {
                save(&d);
                saved += 1;
            }
        }
        assert!(saved > 20, "{name}: {saved}");
    }
}

/// Hakemin bilmedikleri: katmanın donukluğu, yazdırılmazlığı, saydamlığı ve açıklaması; nesnenin saydamlığı ve ek verisi; yazılı
/// çizgi tipi ve genel ölçek. DXF grupları AutoCAD'in yazdığı biçimdedir.
#[test]
fn layer_and_entity_extras_survive() {
    use pegax_model::{LineType, LineTypeElement, LineTypeRecord};
    let mut doc = dxf(
        "0 LAYER 2 ÇİT 62 1 70 1 290 0 1001 AcAecLayerStandard 1000 std 1000 Bahçe_çiti_ş 1001 AcCmTransparency 1071 33554559 \
         0 LAYER 2 AÇIK 62 -2 70 0",
        "",
        "0 LINE 8 AÇIK 10 0 20 0 11 9 21 0 440 33554636 1001 PEGAXCAD 1000 malik=Ali_Işık 1000 not=a=b \
         0 LINE 8 ÇİT 10 0 20 1 11 9 21 1 440 16777216 0 LINE 8 0 10 0 20 2 11 9 21 2",
    );
    let part = |len: f64, text: Option<&str>| LineTypeElement {
        len,
        flags: if text.is_some() { 2 } else { 0 },
        scale: 3.0,
        rot: 0.0,
        dx: 0.7,
        dy: -1.1,
        text: text.map(str::to_owned),
    };
    let elements = vec![part(10.0, None), part(-3.0, Some("x"))];
    doc.set_line_type(LineType { name: "CIT".into(), total: 13.0, elements: elements.clone() });
    doc.line_type_records.push(LineTypeRecord {
        name: "CIT".into(),
        description: String::new(),
        total: 13.0,
        dashes: vec![10.0, -3.0],
        elements,
    });
    doc.linetype_scale = 2.5;
    let check = |d: &Document| {
        let l = |n: &str| &d.layers[d.layer_id(n).unwrap()];
        let m = &l("ÇİT").more;
        // 127/255 opaklık: yarı saydam
        assert_eq!((m.frozen, m.no_plot, m.transparency, m.description.as_str()), (true, true, 50, "Bahçe çiti ş"));
        let m = &l("AÇIK").more;
        assert_eq!((m.frozen, m.off, m.no_plot, m.transparency, l("AÇIK").visible), (false, true, false, 0, false));
        let e: Vec<_> = d.entities.iter().collect();
        assert_eq!(e.iter().map(|e| e.transparency()).collect::<Vec<_>>(), [Some(20), Some(-1), None]);
        assert_eq!(e[0].data(), [("malik".to_string(), "Ali Işık".to_string()), ("not".to_string(), "a=b".to_string())]);
        assert!(e[1].data().is_empty());
        let t = &d.line_types()[d.line_type_id("CIT").unwrap() as usize];
        let x = &t.elements[1];
        assert_eq!((t.total, x.text.as_deref(), x.flags & 2, x.scale, x.dx, x.dy), (13.0, Some("x"), 2, 3.0, 0.7, -1.1));
        assert_eq!(d.linetype_scale, 2.5);
    };
    check(&doc);
    let (_, once) = save(&doc);
    check(&once);
    check(&save(&once).1);
}
