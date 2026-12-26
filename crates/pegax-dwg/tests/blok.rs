//! Blok tanımları ve öznitelikler: okunan her tanım DWG'ye yazılıp yeniden okununca aynıdır (şartname Bölüm 9, T9.11).
//! Tanımın taban noktası 0'a kaydırılarak yazılır; karşılaştırma, kaydedilecek nesneler ([`Model::convert`]) üzerindendir.

use pegax_dwg::write::{write, Stamp};
use pegax_geom::Affine;
use pegax_model::export::{block_name, Ent, Model, Shape, Space};
use pegax_model::hatch::Hatch;
use pegax_model::text::sym_key;
use pegax_model::{Document, Kind, NameId};
use std::path::Path;

fn read(path: &Path) -> Option<Document> {
    let b = std::fs::read(path).unwrap();
    match path.extension()?.to_str()?.to_lowercase().as_str() {
        "dwg" => pegax_dwg::read(&b).ok(),
        "dxf" => pegax_dxf::read(&b).ok(),
        _ => None,
    }
}
fn save(doc: &Document) -> Document {
    let mut out = vec![];
    write(doc, &Stamp::now(), &mut out).unwrap();
    pegax_dwg::read(&out).unwrap()
}

fn list<'a>(m: &Model<'a>, s: &Space<'a>) -> Vec<Ent<'a>> {
    let (mut out, mut one) = (vec![], vec![]);
    // sahipsiz öznitelik düz yazıdır; yerleşimi atılan da atılır
    for i in s.start..s.end {
        m.convert(s, i, &mut one);
        out.append(&mut one);
    }
    // iki noktalı halkanın alanı yoktur, çizilmez: yazılmaz
    let flat = |l: &Vec<f64>| l.len() < 6 || l.len() == 6 && (l[0] - l[4]).hypot(l[1] - l[5]) < 1e-6;
    out.retain(|e| {
        e.is_valid()
            && match &e.shape {
                Shape::Hatch { hatch: None, .. } => false,
                Shape::Hatch { hatch: Some(h), .. } => !h.loops.iter().all(flat),
                _ => true,
            }
    });
    out
}

static EMPTY: std::sync::LazyLock<Hatch> = std::sync::LazyLock::new(Hatch::default);

/// Nesnenin adlardan arındırılmış yazılışı: sayılar ve metinler.
fn words(m: &Model, e: &Ent) -> Vec<String> {
    let name = |n: NameId| sym_key(m.doc.name(n).unwrap_or(""));
    let mut e = e.clone();
    // sınırın "türetilmiş" biti yazılmaz (hakem de yazmaz), hepsi noktalarıyla yazılır (2); görünümü etkilemez
    let mut own = None;
    if let Shape::Hatch { hatch: Some(h), outline, tf } = &mut e.shape {
        let mut x = (*h).clone();
        x.loop_flags.iter_mut().for_each(|f| *f &= !6);
        // kapanışta yinelenen köşe de yazılmaz; ham sınır halkaların kendisidir
        for l in x.loops.iter_mut().filter(|l| l.len() > 6 && l[..2] == l[l.len() - 2..]) {
            l.truncate(l.len() - 2);
        }
        outline.clear();
        // eğim ve taban kayması dosyada noktaların kendisine işlenir
        let t = std::mem::replace(tf, Affine::IDENTITY);
        if t != Affine::IDENTITY {
            let (scale, rot) = ((t.a * t.d - t.b * t.c).abs().sqrt(), t.rot_deg());
            x.loops.iter_mut().flat_map(|l| l.chunks_exact_mut(2)).for_each(|q| (q[0], q[1]) = (t.x(q[0], q[1]), t.y(q[0], q[1])));
            (x.angle, x.scale) = (x.angle + rot, x.scale * scale);
            for l in &mut x.lines {
                (l[1], l[2]) = (t.x(l[1], l[2]), t.y(l[1], l[2]));
                (l[3], l[4]) = (t.a * l[3] + t.c * l[4], t.b * l[3] + t.d * l[4]);
                l[0] += rot;
                l[5..].iter_mut().for_each(|d| *d *= scale);
            }
        }
        // R2000'de renk geçişi yoktur, desenin adında ayraç durmaz; dolgunun kendisi (düz, sınır) aynıdır
        x.grad_color = None;
        x.name = sym_key(&x.name).replace(',', "_");
        // düz dolgunun açısı ve ölçeği olmaz
        if x.solid {
            (x.angle, x.scale) = (0.0, 1.0);
        }
        // taramanın noktası yalnız kotunu taşır
        (e.p[0], e.p[1]) = (0.0, 0.0);
        own = Some(x);
        *h = &EMPTY;
    }
    // dosyada tanımı olmayan çizgi türü düz çizgidir
    let known = |n: &str| ["", "BYLAYER", "BYBLOCK"].contains(&n) || m.doc.line_type_records.iter().any(|l| sym_key(&l.name) == n);
    let linetype = Some(name(e.linetype)).filter(|n| known(n)).unwrap_or("CONTINUOUS".into());
    let mut v = vec![m.layer_name(m.layer(e.layer)).to_string(), linetype, e.tag.map_or(String::new(), name).replace(' ', "_")];
    let mut style = String::new();
    match &mut e.shape {
        Shape::Text(t) => {
            style = std::mem::take(&mut style) + &name(std::mem::replace(&mut t.style, NameId::NONE));
            // hizalı yazının ikinci noktası yoksa kendisi yazılır; geçersiz değerler sınıra çekilir
            t.first = t.first.filter(|f| f[..] != e.p[..3]);
            if !(0.02..=50.0).contains(&t.width_factor) {
                t.width_factor = 1.0;
            }
            if t.height <= 0.0 {
                t.height = 1.0;
            }
            if let Some(m) = &mut t.mtext {
                m.attach = m.attach.clamp(1, 9);
            }
            // boş etiket "0" yazılır
            t.define = t.define.map(|d| (if d.0.is_empty() { "0" } else { d.0 }, d.1));
            // boş ad, Standard stilidir; dosyada çizgi türü ilk nokta 3 değerlidir
            style = if style.is_empty() || style == "0" { "STANDARD".into() } else { style };
        }
        // kotu değişen çoklu çizgi yaylı olamaz
        Shape::Path { bulge, .. } if e.p.chunks_exact(3).any(|q| q[2] != e.p[2]) => bulge.clear(),
        Shape::Insert { name, .. } => {
            v.push(block_name(name));
            *name = "";
        }
        _ => {}
    }
    (e.layer, e.linetype, e.tag) = (NameId::NONE, NameId::NONE, None);
    v.push(style);
    let text = format!("{:?} {:?} {:?} {} {}", e.shape, e.p, e.transparency, e.lineweight, e.linetype_scale);
    let text = text + &format!(" {own:?}");
    v.extend(text.split([' ', ',', '[', ']', '(', ')']).filter(|s| !s.is_empty()).map(str::to_owned));
    v
}
fn same(a: &str, b: &str) -> bool {
    a == b
        || matches!((a.parse::<f64>(), b.parse::<f64>()), (Ok(x), Ok(y)) if (x - y).abs() <= 1e-9 * x.abs().max(1.0) || ((x - y).abs() - 360.0).abs() < 1e-7)
}

/// Karşılaştırılan (blok, nesne, öznitelik tanımı, öznitelik).
fn compare(file: &str, a: &Document, b: &Document) -> [usize; 4] {
    let (ma, mb) = (Model::new(a), Model::new(b));
    let (mut n, mut blocks, mut faults) = ([0; 4], 0, vec![]);
    let mut check = |what: &str, x: Vec<Ent>, y: Vec<Ent>| {
        if x.len() != y.len() {
            faults.push(format!("{file} {what}: {} / {} nesne", x.len(), y.len()));
        }
        for (k, (x, y)) in x.iter().zip(&y).enumerate() {
            let (p, q) = (words(&ma, x), words(&mb, y));
            let at = p.iter().zip(&q).position(|(p, q)| !same(p, q)).or((p.len() != q.len()).then_some(p.len().min(q.len())));
            if let Some(i) = at {
                let part = |v: &[String]| v[i.saturating_sub(4).min(v.len())..(i + 4).min(v.len())].join(" ");
                faults.push(format!("{file} {what} {k} {}: {} ({}) / {} ({})", p[4], part(&p), p.len(), part(&q), q.len()));
            }
            n[1] += 1;
            n[2] += matches!(&x.shape, Shape::Text(t) if t.define.is_some()) as usize;
            n[3] += x.tag.is_some() as usize;
        }
    };
    for block in a.blocks().iter().filter(|b| !b.name.starts_with('*')) {
        let name = block_name(&block.name);
        let other = mb.block(&name).unwrap_or_else(|| panic!("{file}: {name} yok"));
        check(&name, list(&ma, &ma.block(&block.name).unwrap()), list(&mb, &other));
        blocks += 1;
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    // model alanındaki yerleşimler ve öznitelikleri
    let of = |m: &Model, d: &Document| -> Vec<(String, Vec<Option<String>>)> {
        let mut out: Vec<(String, Vec<Option<String>>)> = vec![];
        for e in d.entities.iter().filter(|e| !e.is_paper()) {
            match (e.kind(), e.tag()) {
                (Kind::Insert, _) => out.push((block_name(e.str(0).unwrap_or("")), vec![])),
                (Kind::Text | Kind::Attrib, Some(t)) => {
                    let flags = e.ints().get(5).copied().unwrap_or(0);
                    if e.str(0).unwrap_or("").trim().is_empty() && flags == 0 {
                        continue;
                    }
                    // etikette boşluk ve ayraç durmaz, boş etiket "0" yazılır
                    let tag = m.doc.name(t).unwrap_or("").replace([' ', '/'], "_");
                    let v = format!("{}={}|{flags}", if tag.is_empty() { "0" } else { &tag }, e.str(0).unwrap_or("").trim());
                    if let Some(o) = out.last_mut() {
                        o.1.push(Some(v));
                    }
                }
                _ => {}
            }
        }
        out.retain(|o| !o.1.is_empty());
        out
    };
    n[0] = blocks;
    let (x, y) = (of(&ma, a), of(&mb, b));
    assert_eq!(x.len(), y.len(), "{file}: öznitelikli yerleşim");
    assert!(x == y, "{file}: {:?}", x.iter().zip(&y).find(|(a, b)| a != b));
    n[3] += x.iter().map(|o| o.1.len()).sum::<usize>();
    n
}

#[test]
fn every_block_survives() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata");
    let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().path()).collect();
    files.sort();
    let mut total = [0; 4];
    for f in files {
        let Some(doc) = f.is_file().then(|| read(&f)).flatten() else { continue };
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        let n = compare(&name, &doc, &save(&doc));
        println!("{name}: {n:?}");
        total.iter_mut().zip(n).for_each(|(t, n)| *t += n);
    }
    println!("blok, nesne, tanım, öznitelik: {total:?}");
    assert!(total[0] > 200 && total[2] > 0, "{total:?}");
}

/// Kullanılmayan blok, görünmez öznitelik, tanımın sorusu ve varsayılan değeri.
#[test]
fn definitions_and_hidden_attributes() {
    let text = "0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nRÖGAR\n10\n5\n20\n5\n0\nCIRCLE\n8\n0\n10\n5\n20\n5\n40\n0.5\n\
        0\nATTDEF\n8\nYAZI\n10\n6\n20\n5\n40\n0.4\n1\n101\n3\nBaca adı\n2\nAD\n70\n0\n\
        0\nATTDEF\n8\n0\n10\n6\n20\n4\n40\n0.4\n1\n\n3\nKot?\n2\nKOT\n70\n1\n0\nENDBLK\n\
        0\nBLOCK\n2\nBOŞTA\n10\n0\n20\n0\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n1\n21\n1\n0\nENDBLK\n0\nENDSEC\n\
        0\nSECTION\n2\nENTITIES\n0\nINSERT\n8\n0\n2\nRÖGAR\n66\n1\n10\n100\n20\n100\n\
        0\nATTRIB\n8\n0\n10\n101\n20\n100\n40\n0.4\n1\nB7\n2\nAD\n70\n0\n\
        0\nATTRIB\n8\n0\n10\n101\n20\n99\n40\n0.4\n1\n812.40\n2\nKOT\n70\n1\n0\nSEQEND\n0\nENDSEC\n0\nEOF\n";
    let doc = pegax_dxf::read(text.as_bytes()).unwrap();
    let back = save(&doc);
    assert_eq!(compare("örnek", &doc, &back), [2, 4, 2, 2]);
    let b = back.block("RÖGAR").unwrap().entities.clone();
    let defs: Vec<_> = b.map(|i| back.block_entities.get(i as usize)).filter(|e| e.kind() == Kind::Attdef).collect();
    let of = |k: usize| (defs[k].str(0), defs[k].str(1), defs[k].str(2), defs[k].ints()[5]);
    assert_eq!(of(0), (Some("101"), Some("AD"), Some("Baca adı"), 0));
    assert_eq!(of(1), (Some(""), Some("KOT"), Some("Kot?"), 1));
    // görünmez öznitelik çizilmez
    let d = pegax_model::tessellate(&back, Default::default());
    assert_eq!(d.texts.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["B7"]);
}
