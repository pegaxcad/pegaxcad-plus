//! Ekran etiketleri: yeri, metni, çakışma kuralı, bir milyon nesnede süresi; çizime yazılınca kaynağa bağlılığı.

use pegax_edit::{Editor, TagKind, TagView, Tags};
use pegax_model::{Document, Entity, Kind, NameId};

fn point(name: &str, code: &str, p: [f64; 3]) -> Entity {
    Entity { s: vec![Some(name.into()), Some(code.into())], ..Entity::new(Kind::Point, p.to_vec(), vec![]) }
}
fn text(p: [f64; 2], s: &str) -> Entity {
    let i = vec![0, 0, 0, NameId::NONE.0 as i32, 0];
    Entity { s: vec![Some(s.into())], ..Entity::new(Kind::Text, vec![p[0], p[1], 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0], i) }
}
fn ring(p: &[[f64; 2]]) -> Entity {
    let f = std::iter::once(0.0).chain(p.iter().flat_map(|p| [p[0], p[1], 0.0])).collect();
    Entity::new(Kind::LwPolyline, f, vec![1])
}
fn path(p: &[[f64; 3]]) -> Entity {
    let f = p.iter().flat_map(|p| [p[0], p[1], p[2], 0.0]).collect();
    Entity::new(Kind::Polyline, f, [8, 0, 0].into_iter().chain(p.iter().map(|_| 32)).collect())
}
const ALL: Tags =
    Tags { name: true, level: true, code: true, length: true, corner: true, bearing: true, area_name: true, area: true, triangle: false };
fn view(seen: [f64; 4], pixel: f64, apart: bool) -> TagView<'static> {
    TagView { seen, pixel, size: 13.0, apart, visible: &[], levels: &[] }
}

#[test]
fn every_kind_and_the_order_of_area_names() {
    let mut e = Editor::new(Document::default()).0;
    let square = |x: f64| ring(&[[x, 0.0], [x + 20.0, 0.0], [x + 20.0, 30.0], [x, 30.0]]);
    let with = |mut e: Entity, d: &[(&str, &str)]| {
        e.data = d.iter().map(|d| (d.0.to_owned(), d.1.to_owned())).collect();
        e
    };
    let ids = e
        .commit(
            vec![],
            &[
                point("N12", "ZM", [50.0, 50.0, 100.94]),
                point("N13", "", [60.0, 50.0, f64::NAN]),
                square(0.0),
                text([10.0, 15.0], "128/5"),
                with(square(100.0), &[("ADA", "128"), ("PARSEL", "6")]),
                with(square(200.0), &[("PARSEL", "7"), ("AD", "Park")]),
                path(&[[0.0, 100.0, 102.38], [30.0, 140.0, 103.38]]),
            ],
        )
        .unwrap();
    let l = e.tags(&ALL, &view([-50.0, -50.0, 300.0, 200.0], 0.05, false));
    let of = |id: u32, k: TagKind| l.iter().filter(|t| t.id == Some(id) && t.shown == k).map(|t| t.text.clone()).collect::<Vec<_>>();
    assert_eq!(
        (of(ids[0], TagKind::Name), of(ids[0], TagKind::Level), of(ids[0], TagKind::Code)),
        (vec!["N12".into()], vec!["100.94".into()], vec!["ZM".into()])
    );
    assert_eq!(of(ids[1], TagKind::Level), Vec::<String>::new(), "kotsuz nokta 0 yazmaz");
    assert_eq!(of(ids[2], TagKind::Length), ["20.00", "30.00", "20.00", "30.00"]);
    assert_eq!(of(ids[2], TagKind::Corner), Vec::<String>::new(), "kotsuz çizgide köşe kotu yok");
    assert_eq!([2, 4, 5].map(|k| of(ids[k], TagKind::AreaName)[0].clone()), ["128/5", "128/6", "Park"]);
    assert_eq!(of(ids[2], TagKind::Area), ["600.00 m²"]);
    assert_eq!(of(ids[6], TagKind::Corner), ["102.38", "103.38"]);
    // 30 doğu, 40 kuzey: semt atan(3/4) = 40.9666 grad; 50 m'de 1 m: %2
    assert_eq!(of(ids[6], TagKind::Bearing), ["40.9666 %2.0"]);
    let turn = l.iter().find(|t| t.id == Some(ids[2]) && t.shown == TagKind::Length && t.at == [20.0, 15.0]).unwrap().turn;
    assert!((turn - std::f64::consts::FRAC_PI_2).abs() < 1e-12, "dik kenarın yazısı dik ve okunur");
}

#[test]
fn overlapping_tags_are_hidden_and_come_back_when_zoomed_in() {
    let mut e = Editor::new(Document::default()).0;
    let list: Vec<Entity> = (0..400).map(|i| point(&format!("P{i}"), "", [(i % 20) as f64, (i / 20) as f64, 1.0])).collect();
    e.commit(vec![], &list).unwrap();
    let show = Tags { name: true, ..Tags::default() };
    let mut n = vec![];
    for pixel in [0.1, 0.05, 0.02] {
        let l = e.tags(&show, &view([-1.0, -1.0, 21.0, 21.0], pixel, true));
        // ekranda hiçbir çift üst üste binmez
        let boxes: Vec<[f64; 4]> = l
            .iter()
            .map(|t| {
                let (w, h) = (t.text.len() as f64 * 0.62 * 13.0 * pixel / 2.0, 13.0 * pixel / 2.0);
                [t.at[0] - w, t.at[1] - h, t.at[0] + w, t.at[1] + h]
            })
            .collect();
        for (i, a) in boxes.iter().enumerate() {
            assert!(boxes[..i].iter().all(|b| a[0] >= b[2] - 1e-9 || b[0] >= a[2] - 1e-9 || a[1] >= b[3] - 1e-9 || b[1] >= a[3] - 1e-9));
        }
        n.push(l.len());
    }
    assert!(n[0] < n[1] && n[1] < n[2] && n[2] == 400, "{n:?}");
}

#[test]
fn a_million_objects() {
    let mut e = Editor::new(Document::default()).0;
    let list: Vec<Entity> = (0..1_000_000).map(|i| point("P", "", [(i % 1000) as f64, (i / 1000) as f64, 1.0])).collect();
    e.commit(vec![], &list).unwrap();
    e.prepare();
    let t = std::time::Instant::now();
    let far = e.tags(&ALL, &view([0.0, 0.0, 1000.0, 1000.0], 1.0, true)).len();
    let whole = t.elapsed();
    let t = std::time::Instant::now();
    let near = e.tags(&ALL, &view([400.0, 400.0, 440.0, 425.0], 0.025, true)).len();
    println!("bütünü {whole:?}, yakından {:?}; {far} ve {near} etiket", t.elapsed());
    assert!(far > 500 && far <= 4000 && near > 1000, "{far} {near}");
}

#[test]
fn written_tags_follow_their_source() {
    let mut e = Editor::new(Document::default()).0;
    let id = e
        .commit(
            vec![],
            &[
                ring(&[[0.0, 0.0], [20.0, 0.0], [20.0, 30.0], [0.0, 30.0]]),
                text([10.0, 15.0], "128/5"),
                point("N1", "ZM", [50.0, 50.0, 10.0]),
            ],
        )
        .unwrap();
    let show = Tags { name: true, level: true, length: true, area_name: true, area: true, ..Tags::default() };
    let made = e.write_tags(&show, &[id[0], id[2]], 1.0, "ETIKET").unwrap();
    let texts = |e: &Editor| {
        let t = &e.doc().entities;
        let mut l: Vec<String> = (0..t.len())
            .filter(|i| !t.get(*i).is_deleted() && t.get(*i).kind() == Kind::Text && *i as u32 != id[1])
            .map(|i| t.get(i).str(0).unwrap().to_owned())
            .collect();
        l.sort();
        l
    };
    assert_eq!(made.len(), 6);
    assert_eq!(texts(&e), ["128/5 · 600.00 m²", "20.00", "20.00", "30.00", "30.00", "N1 10.00"]);
    // noktanın kotu ve parselin boyu değişince etiketler aynı adımda değişir
    e.edit(&[id[2]], |p| {
        p.f[2] = 12.5;
        true
    })
    .unwrap();
    assert!(texts(&e).contains(&"N1 12.50".to_owned()), "{:?}", texts(&e));
    e.edit(&[id[0]], |p| {
        (p.f[4], p.f[7]) = (40.0, 40.0);
        true
    })
    .unwrap();
    assert!(texts(&e).contains(&"128/5 · 1200.00 m²".to_owned()), "{:?}", texts(&e));
    assert!(e.undo() && e.undo() && e.undo());
    assert!(texts(&e).is_empty(), "tek adım");
}
