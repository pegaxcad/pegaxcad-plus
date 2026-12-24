//! Yüzey düzeltme, kesit ve yüzeyi kaydetme.

use pegax_terrain::section::{area, Chart};
use pegax_terrain::*;
use std::path::{Path, PathBuf};

fn read(path: &Path) -> Terrain {
    let doc = pegax_io::read_file(path).unwrap();
    Terrain::new(&doc, &mut pegax_model::tessellate(&doc, Default::default()))
}
fn testdata(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata").join(name)
}
fn open() -> (Terrain, Settings, SurfaceInfo) {
    let t = read(&testdata("Ucgen_Model.NCZ"));
    let ground = t.choices().iter().find(|c| matches!(c.source, Source::Triangles { .. })).unwrap().source;
    let s = Settings { ground, ..Default::default() };
    let info = t.update(&s).surface.unwrap();
    (t, s, info)
}

/// Aracın bulduğu elemanlardan ilk `n`'i (çizimin ortasına yakın yerlerde).
fn picks(t: &Terrain, tool: Tool, n: usize) -> Vec<Pick> {
    let b = t.overlay().bounds;
    let at = |k: usize, f: f64| b.min[k] + (b.max[k] - b.min[k]) * f;
    let mut out: Vec<Pick> = vec![];
    for i in 0..400 {
        let (x, y) = (at(0, 0.3 + 0.4 * (i % 20) as f64 / 20.0), at(1, 0.3 + 0.4 * (i / 20) as f64 / 20.0));
        if let Some(p) = t.pick(tool, x, y, 5.0) {
            if !out.iter().any(|o| (o.x, o.y) == (p.x, p.y)) {
                out.push(p);
            }
        }
    }
    assert!(out.len() >= n, "{tool:?}: {}", out.len());
    out.truncate(n);
    out
}

fn add(s: &mut Settings, tool: Tool, p: &Pick, z: Option<f64>) {
    s.edits.push(SourceEdit { source: s.ground, edit: Edit { tool, x: p.x, y: p.y, z } });
}

#[test]
fn edits_change_the_surface_and_undo_restores_it() {
    let (t, mut s, first) = open();
    // köşe kotu: yalnız o köşe
    let p = &picks(&t, Tool::SetZ, 1)[0];
    assert!((t.at(p.x, p.y).unwrap().z - p.z).abs() < 1e-6 && p.shape == [[p.x, p.y]]);
    add(&mut s, Tool::SetZ, p, Some(p.z + 5.0));
    let r = t.update(&s);
    assert!(r.overlay_changed && r.skipped_edits.is_empty());
    assert!((t.at(p.x, p.y).unwrap().z - p.z - 5.0).abs() < 1e-6);
    let info = r.surface.unwrap();
    assert_eq!((info.triangles, info.vertices), (first.triangles, first.vertices));
    assert!((info.area - first.area).abs() < 1e-6);
    // geri al
    s.edits.clear();
    assert_eq!(t.update(&s).surface.unwrap(), first);

    // iç köşe silinince Euler: 1 köşe ve 2 üçgen eksilir, alan aynı kalır
    let inner = picks(&t, Tool::RemoveVertex, 30).into_iter().find(|p| {
        s.edits.clear();
        add(&mut s, Tool::RemoveVertex, p, None);
        t.update(&s).surface.is_some_and(|i| (i.area - first.area).abs() < 1e-6)
    });
    let info = t.update(&s).surface.unwrap();
    assert!(inner.is_some());
    assert_eq!((info.triangles, info.vertices), (first.triangles - 2, first.vertices - 1));

    // üçgen silinince alanı kadar eksilir
    s.edits.clear();
    t.update(&s);
    let p = &picks(&t, Tool::RemoveTriangle, 1)[0];
    let [a, b, c] = p.shape[..] else { panic!("{p:?}") };
    let hole = ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0;
    add(&mut s, Tool::RemoveTriangle, p, None);
    let info = t.update(&s).surface.unwrap();
    assert!(info.triangles == first.triangles - 1 && (first.area - info.area - hole).abs() < 1e-6);
    assert!(t.at(p.x, p.y).is_none());
}

#[test]
fn flipped_edge_keeps_the_area_and_impossible_flips_are_reported() {
    let (t, mut s, first) = open();
    let (mut flipped, mut refused) = (0, 0);
    for p in picks(&t, Tool::Flip, 40) {
        s.edits.clear();
        add(&mut s, Tool::Flip, &p, None);
        let r = t.update(&s);
        let info = r.surface.unwrap();
        assert_eq!((info.triangles, info.vertices), (first.triangles, first.vertices));
        assert!((info.area - first.area).abs() < 1e-6);
        if r.skipped_edits.is_empty() {
            flipped += 1;
            assert!(r.overlay_changed);
        } else {
            refused += 1;
            assert_eq!(r.skipped_edits, [0]);
            assert_eq!(info, first);
        }
    }
    assert!(flipped > 10 && refused > 0, "{flipped} {refused}");
}

/// Tek tek eklenen düzeltmeler ile hepsinin baştan uygulanması aynı yüzeyi verir; başka kaynağın düzeltmesi karışmaz.
#[test]
fn incremental_replay_equals_full_replay() {
    let (t, mut s, _) = open();
    s.edits.push(SourceEdit { source: Source::Points { layer: None }, edit: Edit { tool: Tool::SetZ, x: 0.0, y: 0.0, z: Some(1.0) } });
    let tools = [Tool::SetZ, Tool::Flip, Tool::RemoveVertex, Tool::RemoveTriangle];
    let mut last = None;
    for k in 0..16 {
        let tool = tools[k % 4];
        let p = picks(&t, tool, 5).pop().unwrap();
        add(&mut s, tool, &p, Some(p.z + 1.0));
        last = Some(t.update(&s));
    }
    add(&mut s, Tool::SetZ, &Pick { x: 1.0, y: 1.0, z: 0.0, shape: vec![] }, Some(3.0));
    let last = last.and(Some(t.update(&s))).unwrap();
    assert!(last.skipped_edits.contains(&17), "olmayan köşe: {:?}", last.skipped_edits);
    assert!(!last.skipped_edits.contains(&0), "başka kaynağın düzeltmesi uygulanmaya çalışıldı");
    let (fresh, _, _) = open();
    let full = fresh.update(&s);
    assert_eq!((full.surface, full.skipped_edits, full.contours), (last.surface, last.skipped_edits, last.contours));
    assert_eq!(*fresh.overlay(), *t.overlay());
    // aynı kaynak karşılaştırmada da düzeltilmiş haliyle
    s.reference = Reference::Surface { source: s.ground };
    let v = t.update(&s).volume.unwrap();
    assert_eq!((v.cut, v.fill), (0.0, 0.0));
}

fn charts(bytes: &[u8]) -> [Chart; 2] {
    let mut v = bytes.chunks_exact(8).map(|b| f64::from_le_bytes(b.try_into().unwrap()));
    let r = [(); 2].map(|_| {
        let mut n = || v.next().unwrap() as usize;
        let (n, has, breaks) = (n(), n(), n());
        let mut take = |n: usize| v.by_ref().take(n).collect::<Vec<_>>();
        Chart { d: take(n), z: take(n), reference: take(n * has), breaks: take(breaks) }
    });
    assert!(v.next().is_none());
    r
}

#[test]
fn sections_follow_the_surface() {
    let (t, mut s, _) = open();
    let p = picks(&t, Tool::SetZ, 60);
    let (a, b) = (&p[0], &p[59]);
    s.section.path = vec![[a.x, a.y], [b.x, b.y]];
    let r = t.update(&s);
    assert!(r.sections_changed && !r.overlay_changed && r.cross_area.is_none());
    let [along, across] = charts(&t.sections());
    let length = ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt();
    assert!((along.d[along.d.len() - 1] - length).abs() < 1e-9 && along.reference.is_empty() && across == Chart::default());
    assert!((along.z[0] - a.z).abs() < 1e-6 && (along.z[along.z.len() - 1] - b.z).abs() < 1e-6);
    assert_eq!(along.breaks.len(), 2);

    // en kesit: ekseni boy kesitle aynı kotta; genişlik değişince boy kesit aynı
    s.section.station = Some(length / 2.0);
    s.section.half = 10.0;
    s.reference = Reference::Level { z: a.z };
    let r = t.update(&s);
    let [along, across] = charts(&t.sections());
    let mid = |c: &Chart, d: f64| c.z[c.d.iter().position(|v| *v >= d - 1e-9).unwrap()];
    assert!((mid(&across, 0.0) - mid(&along, length / 2.0)).abs() < 0.05);
    assert_eq!((across.breaks.clone(), across.reference[0]), (vec![-10.0, 0.0, 10.0], a.z));
    let (cross, net) = (r.cross_area.unwrap(), {
        let w = across.d.windows(2).zip(across.z.windows(2));
        w.map(|(d, z)| ((z[0] + z[1]) / 2.0 - a.z) * (d[1] - d[0])).filter(|v| !v.is_nan()).sum::<f64>()
    });
    assert!((cross.cut - cross.fill - net).abs() < 1e-6, "{cross:?} {net}");

    // kaliteyi açmak kesiti eskitmez; köşe kotu eskitir
    s.quality = true;
    assert!(!t.update(&s).sections_changed);
    add(&mut s, Tool::SetZ, a, Some(a.z + 2.0));
    assert!(t.update(&s).sections_changed);
    assert!((charts(&t.sections())[0].z[0] - a.z - 2.0).abs() < 1e-6);
    // uzaklaşmış görünümde çizilen dev hat belleği doldurmaz
    s.section.path = vec![[-1e10, 0.0], [1e10, 1e9]];
    s.section.half = 1e12;
    t.update(&s);
    assert!(t.sections().len() < 2_000_000);
}

#[test]
fn cross_area_splits_at_the_intersection() {
    let c = |z: &[f64]| Chart { d: vec![0.0, 2.0, 4.0], z: z.to_vec(), reference: vec![10.0; 3], breaks: vec![] };
    // 0–2 m: +1 → −1 (iki 0,5 m² üçgen); 2–4 m: −1 → −1 (2 m²)
    assert_eq!(area(&c(&[11.0, 9.0, 9.0])), Some(CrossArea { cut: 0.5, fill: 2.5 }));
    assert_eq!(area(&c(&[11.0, 11.0, f64::NAN])), Some(CrossArea { cut: 2.0, fill: 0.0 }));
    assert_eq!(area(&c(&[f64::NAN; 3])), None);
}

/// Düzeltilmiş yüzey kaydedilip açılınca aynı yüzey ve eğriler gelir.
#[test]
fn saved_surface_reads_back() {
    let (t, mut s, _) = open();
    for (tool, dz) in [(Tool::SetZ, Some(2.0)), (Tool::RemoveVertex, None)] {
        let p = picks(&t, tool, 3).pop().unwrap();
        add(&mut s, tool, &p, dz.map(|d| p.z + d));
        t.update(&s);
    }
    let r = t.update(&s);
    let want = r.surface.unwrap();
    let doc = t.document().unwrap();
    // eğri, yüzeyin o kotundan geçer
    let mut checked = 0;
    for e in doc.entities.iter().filter(|e| e.kind() == pegax_model::document::Kind::LwPolyline) {
        let (level, x, y) = (e.f()[0], (e.f()[1] + e.f()[4]) / 2.0, (e.f()[2] + e.f()[5]) / 2.0);
        if let Some(spot) = t.at(x, y) {
            assert!((spot.z - level).abs() < 1e-3, "{level} {}", spot.z);
            checked += 1;
        }
    }
    assert!(checked * 10 > r.contours * 9, "{checked} / {}", r.contours);
    let dir = std::env::temp_dir().join(format!("pegax-yuzey-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for name in ["yuzey.dwg", "yuzey.ncz"] {
        let path = dir.join(name);
        let saved = pegax_io::save(&path, &doc).unwrap();
        assert_eq!((saved.dropped, saved.written), (0, want.triangles + r.contours), "{name}");
        let back = read(&path);
        let c = back.choices().into_iter().find(|c| matches!(c.source, Source::Triangles { .. })).unwrap();
        assert_eq!(c.layer.to_uppercase(), t.choices()[0].layer.to_uppercase(), "{name}");
        let got = back.update(&Settings { ground: c.source, ..Default::default() });
        let info = got.surface.unwrap();
        assert_eq!((info.triangles, info.vertices, got.contours), (want.triangles, want.vertices, r.contours), "{name}");
        assert!((info.area - want.area).abs() < 1e-3 && (info.z_max - want.z_max).abs() < 1e-3, "{name}: {info:?} {want:?}");
        let saved = pegax_io::read_file(&path).unwrap();
        let drawn = pegax_model::tessellate(&saved, Default::default());
        let count = |l: &str| drawn.layers.iter().find(|x| x.name.to_uppercase() == l).map_or(0, |x| x.count as usize);
        assert_eq!(count("ESYUKSELTI_ARA") + count("ESYUKSELTI_ANA"), r.contours, "{name}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}
