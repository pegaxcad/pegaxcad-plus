//! Adlı yüzeyler: kaynak, sınır, bağ, düzeltme ve denetim (`tasarim/v3/referans/yuzey`).

use pegax_model::document::{Common, Kind};
use pegax_model::Document;
use pegax_terrain::*;
use serde_json::Value;

type P3 = [f64; 3];
fn json(name: &str) -> Value {
    let p = format!("{}/../../tasarim/v3/referans/yuzey/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}
fn close(a: f64, b: f64, by: f64, what: &str) {
    assert!((a - b).abs() <= by, "{what}: {a} beklenen {b}");
}
#[derive(Default)]
struct Sheet(Document, Vec<String>);
impl Sheet {
    fn new() -> Sheet {
        let mut d = Document::default();
        d.ensure_layer0();
        Sheet(d, vec!["0".into()])
    }
    fn layer(&mut self, name: &str) -> pegax_model::document::NameId {
        if !self.1.iter().any(|n| n == name) {
            self.1.push(name.into());
        }
        self.0.add_layer(name, 0xFFFF_FFFF)
    }
    fn points(&mut self, name: &str, p: &[P3]) {
        let l = self.layer(name);
        let e = &mut self.0.entities;
        for p in p {
            e.push_fs(p);
            e.push_str(None);
            e.push_str(None);
            e.finish(Kind::Point, &Common::on(l), e.len() as u32);
        }
    }
    fn line(&mut self, name: &str, p: &[P3]) {
        let l = self.layer(name);
        self.0.push_polyline3(l, p);
    }
    fn flat(&mut self, name: &str, z: f64, p: &[[f64; 2]]) {
        let l = self.layer(name);
        let e = &mut self.0.entities;
        e.push_f(z);
        p.iter().for_each(|p| e.push_fs(&[p[0], p[1], 0.0]));
        e.push_i(0);
        e.finish(Kind::LwPolyline, &Common::on(l), e.len() as u32);
    }
    fn terrain(&self) -> Terrain {
        Terrain::new(&self.0, &mut pegax_model::tessellate(&self.0, Default::default()))
    }
}
fn grid(n: usize, step: f64, z: impl Fn(f64, f64) -> f64) -> Vec<P3> {
    (0..n * n).map(|k| ((k % n) as f64 * step, (k / n) as f64 * step)).map(|(x, y)| [x, y, z(x, y)]).collect()
}
fn named(id: u32, inputs: Vec<Input>) -> Named {
    Named { id, name: format!("Y{id}"), inputs, ..Default::default() }
}
fn at(s: &[Named], id: u32) -> Settings {
    Settings { ground: Source::Named { id }, surfaces: s.to_vec(), ..Default::default() }
}

/// Referans: önizleme, uygulama ve tek tek geri alma.
#[test]
fn the_reference_is_repaired_as_a_list_of_edits() {
    let (d, want) = (json("girdi.json"), json("beklenen.json"));
    let p: Vec<P3> = d["noktalar"].as_array().unwrap().iter().map(|p| [0, 1, 2].map(|k| p[k].as_f64().unwrap())).collect();
    let mut sheet = Sheet::new();
    sheet.points("NOKTA", &p);
    let t = sheet.terrain();
    let breaks =
        d["kirik_hatlar"].as_array().unwrap().iter().map(|e| [0, 1].map(|k| p[e[k].as_u64().unwrap() as usize]).to_vec()).collect();
    let mut s = at(&[Named { breaks, ..named(1, vec![Input::Points { layer: None }]) }], 1);
    s.quality = true;
    let r = t.update(&s);
    let info = r.surfaces[0].info.clone().unwrap();
    assert_eq!(info.triangles as u64, want["ham"]["ucgen"].as_u64().unwrap());
    close(info.area, want["ham"]["alan"].as_f64().unwrap(), 0.05, "ham alan");
    let first = t.problems(Some(1), 3.0, 50).unwrap();
    assert!(first.iter().any(|p| p.kind == "spike") && first.iter().filter(|p| p.kind == "flat").count() == 5);
    let plan = t.propose(Some(1), &Repair { long: 30.0, ridge: false, ..Default::default() }).unwrap();
    let last = &want["adim4_ince"];
    assert_eq!((plan.after.triangles as u64, plan.after.flat, plan.after.thin), (last["ucgen"].as_u64().unwrap(), 4, 0));
    let part = |t: &[[f64; 2]; 3]| ((t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1])).abs() / 2.0;
    close(plan.gone.iter().map(part).sum::<f64>(), info.area - plan.after.area, 0.05, "çıkacak alan");
    close(plan.after.area, last["alan"].as_f64().unwrap(), 0.05, "sonuç alanı");
    // sivri noktanın boşluğu nokta sırasına göre üçgenlenir: referansın sırasıyla 2 805,5 m³ `pegax-tin/tests/onarim.rs`'tedir
    let raw = t.surface(Some(1)).unwrap();
    // önizleme değiştirmez; uygulanan listenin sonucu önizlenendir
    assert_eq!(t.update(&s).surfaces[0].info.as_ref().unwrap().triangles, info.triangles);
    let before = s.edits.clone();
    s.edits.extend(plan.edits.iter().map(|e| SourceEdit { source: s.ground, edit: e.clone() }));
    let r = t.update(&s);
    let now = r.surfaces[0].info.clone().unwrap();
    assert!(r.skipped_edits.is_empty() && r.surfaces[0].skipped.is_empty(), "{r:?}");
    assert_eq!(now.triangles, plan.after.triangles);
    let v = pegax_tin::prism::volume(&raw, pegax_tin::prism::Design::Surface(&t.surface(Some(1)).unwrap()), None);
    close(plan.cut, v.cut, 1e-6, "hacim etkisi");
    close(plan.fill, v.fill, 1e-6, "hacim etkisi");
    assert!(plan.cut > 2500.0 && plan.cut < 3000.0 && plan.fill < 0.1, "{} {}", plan.cut, plan.fill);
    let doubt = t.problems(Some(1), 3.0, 50).unwrap().into_iter().find(|p| p.kind == "doubt").unwrap();
    close(doubt.expected.unwrap(), 108.18, 0.02, "şüpheli kot");
    // JSON'a yazılıp okunan ayar aynı sonucu verir
    let again: Settings = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
    assert_eq!(again, s);
    // tek düzeltme (sivri kot) geri alınır, ötekiler durur
    let k = s.edits.iter().position(|e| e.edit.tool == Tool::RemoveVertex).unwrap();
    s.edits.remove(k);
    assert_eq!(t.update(&s).surfaces[0].info.as_ref().unwrap().vertices, now.vertices + 1);
    s.edits = before;
    assert_eq!(t.update(&s).surfaces[0].info, Some(info));
}

#[test]
fn boundaries_layers_and_dependent_surfaces() {
    let mut sheet = Sheet::new();
    sheet.points("A", &grid(11, 10.0, |x, _| 100.0 + x / 10.0));
    sheet.points("B", &grid(4, 10.0, |_, _| 120.0).iter().map(|p| [p[0] + 30.0, p[1] + 30.0, p[2]]).collect::<Vec<_>>());
    let t = sheet.terrain();
    let square = |a: f64, b: f64| vec![[a, a], [b, a], [b, b], [a, b]];
    let mut a = named(1, vec![Input::Points { layer: Some(1) }]);
    a.holes = vec![square(5.0, 15.0)];
    a.hide = vec![square(70.0, 90.0)];
    let b = named(2, vec![Input::Points { layer: Some(2) }]);
    let both = named(3, vec![Input::Surface { id: 1 }, Input::Surface { id: 2 }]);
    let mut s = at(&[a, b, both], 3);
    let area = |r: &Report, k: usize| r.surfaces[k].info.as_ref().unwrap().area;
    let r = t.update(&s);
    close(area(&r, 0), 9900.0, 1e-6, "delikli");
    close(area(&r, 2), 9900.0, 1e-6, "birleşik");
    let z = |x, y| t.at(x, y).map(|p| p.z);
    assert!(z(10.0, 10.0).is_none());
    close(z(45.0, 45.0).unwrap(), 120.0, 1e-9, "üste gelen");
    close(z(80.0, 80.0).unwrap(), 108.0, 1e-9, "alttaki");
    // gizlenen yerde kot var, eğri yok
    s.ground = Source::Named { id: 1 };
    s.surface_mut(1).unwrap().style.interval = Some(1.0);
    t.update(&s);
    close(z(80.0, 80.0).unwrap(), 108.0, 1e-9, "gizli yerin kotu");
    let (lines, _, _) = t.contour_lines().unwrap();
    assert!(lines.iter().flat_map(|c| &c.points).all(|p| !(p[0] > 70.001 && p[0] < 89.999 && p[1] > 70.001 && p[1] < 89.999)));
    // kaynak değişince ona bağlı yüzey de yenilenir
    s.edits.push(SourceEdit { source: Source::Named { id: 1 }, edit: Edit::new(Tool::Raise, 0.0, 0.0, Some(0.5)) });
    s.ground = Source::Named { id: 3 };
    t.update(&s);
    close(z(80.0, 80.0).unwrap(), 108.5, 1e-9, "yükseltilen kaynak");
    close(z(45.0, 45.0).unwrap(), 120.0, 1e-9, "üstteki");
    // döngü reddedilir, ötekiler çalışır; kalkınca düzelir
    s.surface_mut(1).unwrap().inputs.push(Input::Surface { id: 3 });
    let r = t.update(&s);
    assert_eq!(r.surfaces.iter().filter(|s| s.cycle).count(), 1);
    assert!(r.surfaces[1].info.is_some());
    s.surface_mut(1).unwrap().inputs.pop();
    let r = t.update(&s);
    assert!(r.surfaces.iter().all(|s| !s.cycle && s.info.is_some()));
    // dış sınır; silinen yüzey
    s.surface_mut(1).unwrap().outer = vec![[0.0, 0.0], [50.0, 0.0], [0.0, 50.0]];
    let r = t.update(&s);
    close(area(&r, 0), 1250.0 - 100.0, 1e-6, "dış sınır");
    s.surfaces.remove(0);
    let r = t.update(&s);
    close(area(&r, 1), 900.0, 1e-6, "kalan kaynak");
    assert_eq!(s.next_surface(), 4);
}

#[test]
fn every_edit_tool() {
    let mut sheet = Sheet::new();
    sheet.points("A", &grid(6, 10.0, |x, _| 100.0 + x / 10.0));
    let t = sheet.terrain();
    let mut s = at(&[named(1, vec![Input::Points { layer: None }])], 1);
    let area = 2500.0;
    let run = |s: &mut Settings, e: Edit| {
        s.edits.push(SourceEdit { source: s.ground, edit: e });
        let r = t.update(s);
        assert!(r.skipped_edits.is_empty(), "{:?}", s.edits.last());
        close(r.surface.unwrap().area, area, 1e-6, "alan");
    };
    let z = |x, y| t.at(x, y).unwrap().z;
    run(&mut s, Edit::new(Tool::AddPoint, 13.0, 17.0, None));
    close(z(13.0, 17.0), 101.3, 1e-9, "yüzeyin kotu");
    run(&mut s, Edit { to: vec![[14.0, 18.0, 105.0]], ..Edit::new(Tool::MovePoint, 13.0, 17.0, None) });
    close(z(14.0, 18.0), 105.0, 1e-9, "taşınan nokta");
    let ring = vec![[25.0, 25.0, 0.0], [51.0, 25.0, 0.0], [51.0, 51.0, 0.0], [25.0, 51.0, 0.0]];
    run(&mut s, Edit { to: ring, ..Edit::new(Tool::Raise, 0.0, 0.0, Some(-1.0)) });
    close(z(40.0, 40.0), 103.0, 1e-9, "alçalan alan");
    close(z(10.0, 40.0), 101.0, 1e-9, "alanın dışı");
    // üçgen silinir, boşluk üç köşesinden doldurulur
    let p = t.pick(Tool::RemoveTriangle, 33.0, 3.0, 1.0).unwrap();
    s.edits.push(SourceEdit { source: s.ground, edit: Edit::new(Tool::RemoveTriangle, p.x, p.y, None) });
    close(t.update(&s).surface.unwrap().area, area - 50.0, 1e-6, "boşluk");
    let to = p.shape.iter().map(|c| [c[0], c[1], 0.0]).collect();
    run(&mut s, Edit { to, ..Edit::new(Tool::AddTriangle, 0.0, 0.0, None) });
    // olmayan yere uygulanamaz: söylenir, ötekiler durur
    s.edits.push(SourceEdit { source: s.ground, edit: Edit::new(Tool::AddPoint, -90.0, 0.0, Some(1.0)) });
    let r = t.update(&s);
    assert_eq!((r.skipped_edits.clone(), r.surfaces[0].skipped.clone()), (vec![5], vec![5]));
}

#[test]
fn contours_make_no_flat_triangles() {
    let mut sheet = Sheet::new();
    // koni biçimli tepe: iç içe eğriler, içi boş tepe
    for (k, r) in [50.0, 40.0, 30.0, 20.0, 10.0].into_iter().enumerate() {
        let ring: Vec<[f64; 2]> =
            (0..=24).map(|a| (a % 24) as f64 * std::f64::consts::PI / 12.0).map(|a| [100.0 + r * a.cos(), 100.0 + r * a.sin()]).collect();
        sheet.flat("EGRI", 100.0 + k as f64, &ring);
    }
    let t = sheet.terrain();
    let mut n = named(1, vec![Input::Contours { layer: None }]);
    let flat = |t: &Terrain| t.problems(Some(1), 3.0, 0).unwrap().iter().filter(|p| p.kind == "flat").count();
    t.update(&at(&[n.clone()], 1));
    assert!(flat(&t) > 5);
    n.fit = true;
    t.update(&at(&[n], 1));
    assert_eq!(flat(&t), 0);
    let top = t.at(100.0, 101.0).unwrap().z;
    assert!(top > 104.0 && top <= 104.5, "{top}");
}

#[test]
fn styles_bands_groups_and_control_points() {
    let mut sheet = Sheet::new();
    sheet.line("X", &[[0.0, 0.0, 1.0], [1.0, 0.0, 1.0]]);
    let t = sheet.terrain();
    t.set_groups(Groups::from([("G".into(), grid(11, 10.0, |x, _| 100.0 + if x < 50.0 { x / 10.0 } else { 5.0 + (x - 50.0) / 100.0 }))]));
    let mut s = at(&[named(1, vec![Input::Group { name: "G".into() }])], 1);
    let st = &mut s.surfaces[0].style;
    (st.interval, st.major, st.half, st.half_gap, st.shade) = (Some(0.5), 2, true, 20.0, Shade::Level);
    (st.label_gap, st.label_height, st.colors[1]) = (40.0, 1.0, Some(0x12_3456));
    let r = t.update(&s);
    close(r.bands.iter().map(|b| b.area).sum(), 10_000.0, 1e-6, "bantların alanı");
    assert!(r.bands.len() > 3 && r.bands.len() <= 8 && r.bands.windows(2).all(|w| w[0].to == w[1].from));
    let (lines, half, labels) = t.contour_lines().unwrap();
    // 100,5 … 105,0 ve 105,5; yarım eğri yalnız yatık yarıda: 105,25
    assert_eq!(lines.iter().filter(|c| c.major).count(), lines.iter().filter(|c| c.level.fract() == 0.0).count());
    assert_eq!(half.iter().map(|c| c.level).collect::<Vec<_>>(), [105.25]);
    assert!(labels.len() >= 2 * lines.iter().filter(|c| c.major && c.level > 100.0).count() && labels[0].color == 0xFF12_3456u32 as i32);
    let c = t.compare(Some(1), &[[20.0, 50.0, 102.10], [40.0, 50.0, 103.95], [70.0, 20.0, 105.2], [500.0, 0.0, 1.0]]).unwrap();
    assert_eq!((c.count, c.outside, c.worst), (4, 1, Some(0)));
    close(c.max, 0.10, 1e-9, "en büyük");
    close(c.mean, 0.05 / 3.0, 1e-9, "ortalama");
    close(c.rms, ((0.01f64 + 0.0025) / 3.0).sqrt(), 1e-9, "karesel ortalama");
    let water = t.water(Some(1), 95.0, 33.0);
    assert!(water.len() > 1);
    close(water.last().unwrap()[0], 0.0, 1e-6, "su batıya akar");
}
